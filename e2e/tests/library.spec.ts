// The Library: find a record, edit it, save, undo, add, copy, delete, and see it all in
// Changes, read back through the API each time.
import { expect, test } from '../harness/fixtures';
import { App } from '../harness/app';

test('Home opens on the stock world', async ({ app, page }) => {
  await app.goto();
  await expect(page.getByText('You are working on')).toBeVisible();
  await expect(page.getByText('Nothing is waiting to publish.')).toBeVisible();
  await app.changes.expectCount(0);
  await app.place('Library');
  await expect(page.getByRole('navigation', { name: 'Tables' })).toBeVisible();
});

test('finding an item by name or number', async ({ app }) => {
  const list = await app.table('Items');
  await list.expectCount(/^[\d,]+ items$/);
  await list.find('hauberk');
  await expect(list.row('chainmail hauberk')).toBeVisible();
  await list.row('chainmail hauberk').click();
  await expect(app.card().title).toHaveText('chainmail hauberk');
  await expect(app.page).toHaveURL(/#\/items\/14$/);
});

test('editing an item saves it, and Changes lists it', async ({ app, api }) => {
  const card = await app.record('Items', [14]);
  await expect(card.title).toHaveText('chainmail hauberk');
  await card.set('AC', 181);
  await card.set('Worn', 'Legs · 9');
  await card.save();

  const row = await api.row('Items', [14]);
  expect(row.values['AC']).toBe(181);
  expect(row.values['Worn On']).toBe(9);
  expect(row.published).toEqual({ was: expect.objectContaining({ AC: 180, 'Worn On': 11 }) });
  const changes = await api.changes();
  expect(changes).toEqual([expect.objectContaining({ table: 'items', how: 'changed', what: 'item 14', name: 'chainmail hauberk' })]);

  await app.changes.expectCount(1);
  await app.changes.open();
  await expect(app.changes.rows).toHaveCount(1);
  await expect(app.changes.rows.first()).toContainText('chainmail hauberk');
  await expect(app.changes.rows.first()).toContainText('changed');
  await app.changes.close();

  // the list marks it, and the Changed chip shows only it
  const list = app.list();
  await list.chip('Changed').click();
  await expect(list.rows).toHaveCount(1);
  await expect(list.rows.first()).toContainText('chainmail hauberk');
});

test('a record changed in another tab since the card opened is not overwritten', async ({ app, api, page }) => {
  const mine = await app.record('Items', [14]);
  const other = new App(await page.context().newPage());
  const theirs = await other.record('Items', [14]);

  // edits to different fields both stand
  await theirs.set('AC', 177);
  await theirs.save();
  await mine.set('Weight', 99);
  await mine.save();
  let row = await api.row('Items', [14]);
  expect([row.values['AC'], row.values['Weight']]).toEqual([177, 99]);

  // the same field: the second save is refused, its card shows theirs with its own edit kept
  await theirs.set('AC', 150);
  await theirs.save();
  await mine.set('AC', 160);
  await mine.root.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(app.toast('changed since you opened it')).toBeVisible();
  expect((await api.row('Items', [14])).values['AC']).toBe(150);
  await expect(mine.field('AC')).toHaveValue('160');
  // saving again puts it over theirs
  await mine.save();
  row = await api.row('Items', [14]);
  expect(row.values['AC']).toBe(160);
});

test('undo and redo from the Changes tray', async ({ app, api }) => {
  const card = await app.record('Items', [14]);
  await card.set('AC', 181);
  await card.save();
  await app.changes.expectCount(1);

  await app.changes.undo();
  await app.changes.expectCount(0);
  await expect(card.field('AC')).toHaveValue('180');
  expect((await api.row('Items', [14])).values['AC']).toBe(180);
  expect(await api.changes()).toEqual([]);

  await app.changes.redo();
  await app.changes.expectCount(1);
  await expect(card.field('AC')).toHaveValue('181');
  expect((await api.row('Items', [14])).values['AC']).toBe(181);
});

test('undo from the saved toast, and with Ctrl+Z', async ({ app, api }) => {
  const card = await app.record('Monsters', [1]);
  await expect(card.title).toHaveText('giant rat');
  await card.set('Name', 'giant cave rat');
  await card.save();
  expect((await api.row('Monsters', [1])).values['Name']).toBe('giant cave rat');
  await app.changes.expectCount(1);

  await app.toast(/^Saved monster 1/).getByRole('button', { name: 'Undo' }).click();
  await expect(card.title).toHaveText('giant rat');
  await app.changes.expectCount(0);
  expect((await api.row('Monsters', [1])).values['Name']).toBe('giant rat');

  await card.set('Name', 'giant sewer rat');
  await card.save();
  await app.changes.expectCount(1);
  await app.undoKey();
  await app.changes.expectCount(0);
  expect((await api.row('Monsters', [1])).values['Name']).toBe('giant rat');
  await app.redoKey();
  await app.changes.expectCount(1);
  expect((await api.row('Monsters', [1])).values['Name']).toBe('giant sewer rat');
});

test('editing a room, keyed by map and room', async ({ app, api }) => {
  const card = await app.record('Rooms', [1, 1]);
  await expect(card.title).toHaveText('Town Gates');
  await card.view('All fields');
  await card.set('Name', 'Old Town Gates');
  await card.save();
  expect((await api.row('Rooms', [1, 1])).values['Name']).toBe('Old Town Gates');
  expect(await api.changes()).toEqual([expect.objectContaining({ table: 'rooms', how: 'changed', what: 'room 1/1' })]);
});

test('Discard puts the fields back and saves nothing', async ({ app, api }) => {
  const card = await app.record('Items', [14]);
  await card.set('AC', 999);
  await card.discard();
  await expect(card.field('AC')).toHaveValue('180');
  expect((await api.row('Items', [14])).values['AC']).toBe(180);
  await app.changes.expectCount(0);
});

test('New adds a record, and undo takes it away', async ({ app, api }) => {
  const list = await app.table('Items');
  const card = await list.create([5000]);
  await expect(app.page).toHaveURL(/#\/items\/5000$/);
  await expect(app.toast(/^Added item 5000/)).toBeVisible();
  expect(await api.rowIfAny('Items', [5000])).not.toBeNull();
  expect(await api.changes()).toEqual([expect.objectContaining({ table: 'items', how: 'added', what: 'item 5000' })]);

  await card.set('Name', 'test blade');
  await card.save();
  expect((await api.row('Items', [5000])).values['Name']).toBe('test blade');
  await list.find('test blade');
  await expect(list.row('test blade')).toBeVisible();

  await app.changes.undo(); // the name
  await app.changes.undo(); // the record
  await app.changes.expectCount(0);
  expect(await api.rowIfAny('Items', [5000])).toBeNull();
});

test('Copy makes a new record with the same fields', async ({ app, api }) => {
  const card = await app.record('Items', [14]);
  await card.copy([5001]);
  await expect(app.page).toHaveURL(/#\/items\/5001$/);
  await expect(card.title).toHaveText('chainmail hauberk');
  const [a, b] = await Promise.all([api.row('Items', [14]), api.row('Items', [5001])]);
  expect(b.values['AC']).toBe(a.values['AC']);
  expect(b.values['Name']).toBe(a.values['Name']);
});

test('Delete removes a record, and undo puts it back', async ({ app, api }) => {
  const card = await app.record('Items', [14]);
  await card.delete();
  expect(await api.rowIfAny('Items', [14])).toBeNull();
  expect(await api.changes()).toEqual([expect.objectContaining({ table: 'items', how: 'deleted', what: 'item 14' })]);
  await app.changes.expectCount(1);

  await app.changes.undo();
  await app.changes.expectCount(0);
  expect((await api.row('Items', [14])).values['Name']).toBe('chainmail hauberk');
});

test('taking one change back from its row in the tray', async ({ app, api }) => {
  await api.save('Items', [14], { AC: 181 });
  await api.save('Items', [15], { AC: 201 });
  await app.goto('#/items/14');
  await app.changes.expectCount(2);
  await app.changes.open();
  await expect(app.changes.rows).toHaveCount(2);
  await app.changes.rows.filter({ hasText: 'scalemail tunic' }).getByRole('button', { name: /^Take back/ }).click();
  await app.changes.expectCount(1);
  expect((await api.row('Items', [15])).values['AC']).toBe(200);
  expect((await api.row('Items', [14])).values['AC']).toBe(181);
});

test('a record the world lacks says so', async ({ app, page }) => {
  await app.goto('#/items/1');
  await expect(page.getByText('There is no item 1 in this world.')).toBeVisible();
});

test('a number field left blank saves as 0', async ({ app, api }) => {
  const card = await app.record('Items', [14]);
  await card.set('AC', '');
  await card.save();
  expect((await api.row('Items', [14])).values['AC']).toBe(0);
});

test("a field's problem shows under it, clear of the strip beside it", async ({ app }) => {
  const card = await app.record('Items', [14]);
  await card.set('AC', 'abc');
  const why = app.page.getByRole('status').filter({ hasText: 'Not a number.' });
  await expect(why).toBeVisible();
  const input = (await card.field('AC').boundingBox())!;
  const reason = (await why.boundingBox())!;
  expect(reason.y).toBeGreaterThanOrEqual(input.y + input.height - 1);
  expect(reason.x + reason.width).toBeLessThanOrEqual(input.x + 160);
});

test('Delete says what still names the record', async ({ app }) => {
  await app.record('Items', [14]);
  await app.page.getByRole('button', { name: 'Delete item 14' }).click();
  await expect(app.page.getByText('Still named by 3 monsters and 2 shops, which will then name an item that is not there.')).toBeVisible();
  await app.page.getByRole('button', { name: 'Keep it' }).click();
});

test('searching "dark" offers the Starlight theme before records', async ({ app, page }) => {
  await app.goto();
  await page.keyboard.press('Control+k');
  const pal = page.locator('.palette[role=dialog]');
  await pal.getByRole('combobox').fill('dark mode');
  const first = pal.getByRole('option').first();
  await expect(first).toContainText('Theme:');
  await pal.getByRole('combobox').fill('dark');
  await expect(pal.getByRole('option').first()).toContainText('Theme:');
  await pal.getByRole('option', { name: /Theme: Starlight/ }).click();
  await expect(page.locator('html')).toHaveAttribute('data-dd', 'starlight');
});
