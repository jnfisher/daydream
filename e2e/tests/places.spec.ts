// Moving around the app with a world open: Home, the Ctrl+K palette, Health's fixes, a card's
// problems and Compare. What the page writes is read back through the API.
import { expect, test } from '../harness/fixtures';
import { CardProblems, CompareSheet, HomePage, Inspector, Palette } from '../harness/places';

test.describe('Home', () => {
  test('greets the open world and counts what is in it', async ({ app, api, page }) => {
    await app.goto();
    const home = new HomePage(page);
    await expect(home.sentence).toContainText('You are working on');
    await expect(home.sentence).toContainText('Nothing is waiting to publish.');
    await expect(home.card('Waiting to publish')).toContainText('Nothing yet.');
    await expect(home.card('Recent saves')).toContainText('No saves yet in this world.');
    // the tiles count every record, as the API has them
    for (const [table, many] of [['Items', 'items'], ['Monsters', 'monsters'], ['Rooms', 'rooms']] as const) {
      expect(await home.tileCount(many), table).toBe((await api.rows(table)).length);
    }
    await home.tile('items').click();
    await expect(page).toHaveURL(/#\/items$/);
  });

  test('shows a save waiting to publish, and undoes it from Recent saves', async ({ app, api, page }) => {
    await api.save('Items', [14], { AC: 181 });
    await app.goto();
    const home = new HomePage(page);
    await expect(home.sentence).toContainText('You have 1 change waiting to publish.');
    await expect(home.card('Waiting to publish')).toContainText('chainmail hauberk');
    await expect(home.root.getByRole('link', { name: 'Publish 1 change' })).toBeVisible();
    const saves = home.card('Recent saves');
    await expect(saves.locator('li')).toHaveCount(1);
    await saves.getByRole('button', { name: 'Undo' }).click();
    await expect(home.sentence).toContainText('Nothing is waiting to publish.');
    expect((await api.row('Items', [14])).values['AC']).toBe(180);
    await expect(saves.locator('li').first()).toContainText('undone');
    // and redo puts it back
    await saves.getByRole('button', { name: 'Redo' }).click();
    await expect(home.sentence).toContainText('You have 1 change waiting to publish.');
    expect((await api.row('Items', [14])).values['AC']).toBe(181);
  });

  test('lists the records opened lately', async ({ app, page }) => {
    await app.record('Items', [14]);
    await app.record('Monsters', [1]);
    await app.place('Home');
    const recent = new HomePage(page).card('Pick up where you left off');
    await expect(recent.locator('li')).toHaveCount(2);
    await expect(recent.locator('li').first()).toContainText('giant rat');
    await recent.getByRole('link', { name: /chainmail hauberk/ }).click();
    await expect(page).toHaveURL(/#\/items\/14$/);
    await expect(app.card().title).toHaveText('chainmail hauberk');
  });

  test('Health keeps what came with the game apart, and still trims it', async ({ app, api, page }) => {
    const before = (await api.get('/api/checks/health')).checks.find((c: { id: string }) => c.id === 'spaces');
    expect(before.level).not.toBe('ok');
    // the stock world has them too, so they are no news
    expect(before.new.records).toBe(0);
    const n: number = before.stock.records;
    expect(n).toBeGreaterThan(0);
    const first: number[] = before.stock.list[0].key;
    expect((await api.row('Textblocks', first)).values['Data']).toMatch(/[ \t]+\r?\n?$/);

    await app.goto();
    const home = new HomePage(page);
    // Health reads the whole world (seconds, and more with three other worlds busy beside it),
    // and reads it again after the fix
    const scan = { timeout: 30_000 };
    await expect(home.root.locator('.health')).toContainText('Nothing here needs you', scan);
    await home.root.getByRole('button', { name: /Came with MajorMUD 1\.11p/ }).click();
    const line = home.health(/in stray spaces/);
    await expect(line).toContainText(`${n} text blocks end in stray spaces`, scan);
    await line.getByRole('button', { name: 'Fix these anyway' }).click();
    await expect(app.toast(`Trimmed the ends of ${n} text blocks.`)).toBeVisible(scan);
    await expect(home.health(/in stray spaces/)).toHaveCount(0, scan);

    const after = (await api.get('/api/checks/health')).checks.find((c: { id: string }) => c.id === 'spaces');
    expect(after.level).toBe('ok');
    expect((await api.row('Textblocks', first)).values['Data']).not.toMatch(/[ \t]+\r?\n?$/);
    expect((await api.changes()).length).toBe(n);
    await app.changes.expectCount(n);
  });
});

test.describe('the palette', () => {
  test('Ctrl+K finds a record by name and opens it beside the page', async ({ app, page }) => {
    await app.goto();
    const pal = new Palette(page);
    await pal.openWithKeys();
    await pal.type('chainmail hauberk');
    const hit = pal.group('Records').getByRole('option', { name: /^chainmail hauberk Item 14 / });
    await expect(hit).toBeVisible();
    await hit.click();
    await expect(pal.root).toBeHidden();
    const beside = new Inspector(page);
    await expect(beside.root).toHaveAttribute('aria-label', /14$/);
    await expect(beside.title).toHaveText('chainmail hauberk');
    // the page under it stays where it was
    await expect(page).toHaveURL(/#\/home$/);
    await beside.close();
  });

  test('a number narrowed to a table, and Shift+Enter opens its full page', async ({ app, page }) => {
    await app.goto();
    const pal = new Palette(page);
    await pal.openFromTopBar();
    await pal.type('monster 1');
    await expect(pal.group('Records').getByRole('option', { name: /^giant rat Monster 1 / })).toBeVisible();
    // the first answer is the one Enter takes
    await expect(pal.selected).toContainText('giant rat');
    await page.keyboard.press('Shift+Enter');
    await expect(page).toHaveURL(/#\/monsters\/1$/);
    await expect(app.card().title).toHaveText('giant rat');
  });

  test('jumps to a place and runs a command', async ({ app, page }) => {
    await app.goto();
    const pal = new Palette(page);
    await pal.openWithKeys();
    await pal.type('workshop');
    await pal.group('Go to').getByRole('option', { name: /^Workshop / }).click();
    await expect(page.locator('a.rail-item[aria-current=page]', { hasText: 'Workshop' })).toBeVisible();
    await expect(page).toHaveURL(/#\/workshop$/);

    await pal.openWithKeys();
    await pal.type('theme starlight');
    await pal.group('Commands').getByRole('option', { name: /^Theme: Starlight/ }).click();
    expect(await page.evaluate(() => document.documentElement.dataset.dd)).toBe('starlight');
  });

  test('says so when nothing matches', async ({ app, page }) => {
    await app.goto();
    const pal = new Palette(page);
    await pal.openWithKeys();
    await pal.type('zzqqxx nothing like it');
    await expect(pal.root.getByRole('option')).toHaveCount(0);
    await page.keyboard.press('Escape');
    await expect(pal.root).toBeHidden();
  });
});

test.describe('a card', () => {
  test('its problems: a fix fills in the field, and Save keeps it', async ({ app, api, page }) => {
    const health = await api.get('/api/checks/health');
    const key: number[] = health.checks.find((c: { id: string }) => c.id === 'spaces').list[0].key;
    const was = String((await api.row('Textblocks', key)).values['Data']);

    const card = await app.record('Textblocks', key);
    const probs = new CardProblems(page);
    await expect(probs.pill).toBeVisible();
    await probs.open();
    const line = probs.line('The text ends in stray spaces.');
    await line.getByRole('button', { name: 'Trim them' }).click();
    await expect(card.saveButton).toBeEnabled();
    await card.save();
    const now = String((await api.row('Textblocks', key)).values['Data']);
    expect(now).toBe(was.replace(/[ \t]+(\r?\n)?$/, '$1'));
    await expect(probs.pill).not.toContainText('stray');
  });

  test('Compare puts it beside others, and a value clicked is copied in', async ({ app, api, page }) => {
    const card = await app.record('Items', [14]);
    const cmp = new CompareSheet(page);
    await cmp.open();
    await expect(cmp.others.first()).toBeVisible();
    await expect(cmp.mine('AC')).toHaveText('180');
    const other = cmp.diffs('AC').first();
    await expect(other).toBeVisible();
    const value = (await other.innerText()).trim();
    expect(value).not.toBe('180');
    // Only what differs hides the rows that agree
    await cmp.onlyDiffers.check();
    await expect(cmp.row('AC')).toBeVisible();
    await other.click();
    await expect(cmp.mine('AC')).toHaveText(value);
    await cmp.close();
    expect(await card.value('AC')).toBe(value);
    await card.save();
    expect(String((await api.row('Items', [14])).values['AC'])).toBe(value);
  });
});
