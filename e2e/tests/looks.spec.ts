// Themes (Daydream, Starlight, matching the system) and the phone: every place loads on a
// phone's screen with nothing wider than it, the rail along the bottom.
import { devices } from '@playwright/test';
import { expect, test } from '../harness/fixtures';
import { lightness, ThemeMenu } from '../harness/places';

test.describe('themes', () => {
  test('Starlight is picked from the menu, remembered, and kept after a reload', async ({ app, page }) => {
    await app.goto();
    const theme = new ThemeMenu(page);
    expect(await theme.applied()).toBeNull();
    const light = await theme.background();
    expect(lightness(light)).toBeGreaterThan(180);

    await theme.pick('Starlight');
    expect(await theme.applied()).toBe('starlight');
    expect(await theme.stored()).toBe('starlight');
    await expect.poll(async () => lightness(await theme.background())).toBeLessThan(80);

    await page.reload();
    await app.ready();
    expect(await theme.applied()).toBe('starlight');
    expect(lightness(await theme.background())).toBeLessThan(80);

    await theme.pick('Daydream');
    expect(await theme.applied()).toBe('daydream');
    expect(await theme.stored()).toBe('daydream');
    await expect.poll(async () => lightness(await theme.background())).toBeGreaterThan(180);
  });

  test('Match my system follows the system’s light or dark', async ({ app, page }) => {
    await app.goto();
    const theme = new ThemeMenu(page);
    await theme.pick('Starlight');
    await theme.pick('Match my system');
    expect(await theme.applied()).toBeNull();
    expect(await theme.stored()).toBe('auto');
    await expect.poll(async () => lightness(await theme.background())).toBeGreaterThan(180);
    await page.emulateMedia({ colorScheme: 'dark' });
    await expect.poll(async () => lightness(await theme.background())).toBeLessThan(80);
    await page.emulateMedia({ colorScheme: 'light' });
    await expect.poll(async () => lightness(await theme.background())).toBeGreaterThan(180);
  });

  test('every place draws in Starlight with no error', async ({ app, page }) => {
    await page.addInitScript(() => localStorage.setItem('dd-theme', 'starlight'));
    for (const hash of PLACES) {
      await app.goto(hash);
      expect(await page.evaluate(() => document.documentElement.dataset.dd), hash).toBe('starlight');
      await expect(page.locator('.dd-main > .place:not([hidden])'), hash).toBeVisible();
    }
  });
});

/** Every place, and a record of each kind, by its link. */
const PLACES = ['#/home', '#/world', '#/items', '#/items/14', '#/monsters/1', '#/rooms/1/1', '#/story', '#/story/monsters/39', '#/players', '#/workshop', '#/workshop/fight/1', '#/worlds', '#/publish'];

test.describe('on a phone', () => {
  // Chromium sized and touched as an iPhone 13 (the tests run in Chromium only)
  const { defaultBrowserType: _, ...phone } = devices['iPhone 13'];
  test.use(phone);

  for (const hash of PLACES) {
    test(`${hash} fits the screen`, async ({ app, page }) => {
      await app.goto(hash);
      const shown = page.locator('.dd-main > .place:not([hidden])');
      await expect(shown).toBeVisible();
      // the place has drawn something, not just its frame
      await expect.poll(async () => (await shown.innerText()).trim().length, { timeout: 30_000 }).toBeGreaterThan(10);
      await page.waitForTimeout(300);
      const wide = await page.evaluate(() => ({ page: document.documentElement.scrollWidth, screen: window.innerWidth }));
      expect(wide.page, `the page is ${wide.page}px wide on a ${wide.screen}px screen`).toBeLessThanOrEqual(wide.screen);
      // the rail runs along the bottom
      const rail = await page.locator('#dd-rail').boundingBox();
      const vp = page.viewportSize()!;
      expect(rail).not.toBeNull();
      expect(rail!.y).toBeGreaterThan(vp.height / 2);
      expect(rail!.width).toBeGreaterThan(vp.width * 0.9);
    });
  }

  test('the search button and the rail work by touch', async ({ app, page }) => {
    await app.goto();
    await page.getByRole('button', { name: /^Search everything/ }).tap();
    const pal = page.locator('.palette[role=dialog]');
    await expect(pal).toBeVisible();
    await pal.getByRole('combobox').fill('chainmail');
    await expect(pal.getByRole('option', { name: /^chainmail hauberk Item 14/ })).toBeVisible();
    await page.keyboard.press('Escape');
    await page.locator('a.rail-item', { hasText: 'Library' }).tap();
    await expect(page.locator('a.rail-item[aria-current=page]', { hasText: 'Library' })).toBeVisible();
  });

  test('Build mode on a phone digs with buttons', async ({ app, api, page }) => {
    await app.goto('#/world');
    // the map is laid out before Build starts on its start room
    await expect(page.getByText('3,463 rooms')).toBeVisible({ timeout: 30_000 });
    await page.waitForTimeout(1_500);
    await page.getByRole('button', { name: /^Build/ }).first().tap();
    const pad = page.getByRole('group', { name: 'Dig, join or walk' });
    await expect(pad).toBeVisible({ timeout: 30_000 });
    // the first press picks the start room, as the arrow keys do; the next one digs or joins
    await pad.getByRole('button', { name: 'northeast' }).tap();
    await expect(pad.getByRole('button', { name: 'Name the room' })).toBeEnabled();
    await pad.getByRole('button', { name: 'northeast' }).tap();
    await expect.poll(async () => (await api.changes()).length).toBeGreaterThan(0);
  });

  test("a save's toast stands clear of the rail and the card's list", async ({ app, page }) => {
    const card = await app.record('Items', [14]);
    await card.set('AC', 181);
    await card.save();
    const toast = page.locator('.toasts').getByText('Saved item 14');
    await expect(toast).toBeVisible();
    const t = (await toast.boundingBox())!;
    const rail = (await page.locator('#dd-rail').boundingBox())!;
    const peek = (await page.locator('.peek').boundingBox())!;
    expect(t.y + t.height).toBeLessThanOrEqual(Math.min(rail.y, peek.y));
  });
});
