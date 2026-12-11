// The World map's Select tool (V): rooms picked with a box, a lasso, the brush and the wand, and
// fields set on them all as one save; and Paint, which puts a field onto the rooms a stroke goes
// over, a save for each stroke. The rooms are a grid seeded on map 30 (unused by the stock
// world), so the layout is known; every edit is read back through the API.
import { expect, test } from '../harness/fixtures';
import { MapApi, WorldMap } from '../harness/map';
import { around, PickBar, seedGrid } from '../harness/map-select';

test.use({ reducedMotion: 'reduce', viewport: { width: 1600, height: 1000 } });

const M = 30;
const ALL = [1, 2, 3, 4, 5, 6];

/**
 * Map 30 as a grid, open with the Select tool up:
 *   1 2 3
 *   4 5 6
 */
async function grid(page: import('@playwright/test').Page, api: import('../harness/api').Api, values?: (n: number) => Record<string, string | number>) {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await seedGrid(maps, M, 3, 2, values);
  await world.open(M);
  const bar = new PickBar(page, world);
  await bar.open();
  return { world, maps, bar };
}

const field = async (api: import('../harness/api').Api, col: string, rooms = ALL) => Promise.all(rooms.map(async (n) => (await api.row('Rooms', [M, n])).values[col]));

test('a box picks the rooms inside it, and a field set on them is one save that one undo takes back', async ({ page, api, app }) => {
  const { world, bar } = await grid(page, api);
  await bar.expectPicked(0);
  await world.drag(await around(world, 1, 5));
  await bar.expectPicked(4);
  await expect(bar.shared('Light')).toHaveText(/regular light$/i);
  const steps = (await api.history()).steps.length;

  await bar.set('Light', async (form) => {
    await form.locator('input.num').fill('-250');
  });
  await world.saved('Set light on 4 rooms');
  expect(await field(api, 'Light')).toEqual([-250, -250, 0, -250, -250, 0]);
  expect((await api.history()).steps.length).toBe(steps + 1);
  await expect(bar.shared('Light')).toHaveText(/pitch black$/i);

  await app.undoKey();
  await expect.poll(() => field(api, 'Light')).toEqual([0, 0, 0, 0, 0, 0]);
});

test('a lasso picks what it goes around; Shift adds a room and Alt takes one away', async ({ page, api }) => {
  const { world, bar } = await grid(page, api);
  await bar.tool('Lasso');
  const [a, b] = await around(world, 2, 6);
  // around 2, 3, 5 and 6, as a loop drawn by hand
  await world.drag([a, { x: b.x, y: a.y }, b, { x: a.x, y: b.y }, { x: a.x, y: a.y + 2 }]);
  await bar.expectPicked(4);

  await page.keyboard.down('Shift');
  await world.click(1);
  await page.keyboard.up('Shift');
  await bar.expectPicked(5);
  await page.keyboard.down('Alt');
  await world.click(6);
  await page.keyboard.up('Alt');
  await bar.expectPicked(4);

  await bar.set('Name', async (form) => {
    await form.getByRole('textbox', { name: 'Name' }).fill('Gallery');
  });
  await world.saved('Set name on 4 rooms');
  expect(await field(api, 'Name')).toEqual(['Gallery', 'Gallery', 'Gallery', 'Grid 4', 'Gallery', 'Grid 6']);
});

test('the monsters and room type of the rooms picked are set together', async ({ page, api, app }) => {
  const { world, bar } = await grid(page, api);
  await world.drag(await around(world, 4, 6));
  await bar.expectPicked(3);

  await bar.set('Monsters', async (form) => {
    await form.locator('select').selectOption('2');
    const nums = form.locator('input.num');
    await nums.nth(0).fill('3');
    await nums.nth(1).fill('9');
    await nums.nth(2).fill('4');
  });
  await world.saved('Set monsters on 3 rooms');
  expect(await field(api, 'Mon Type', [4, 5, 6])).toEqual([2, 2, 2]);
  expect(await field(api, 'Min Index', [4, 5, 6])).toEqual([3, 3, 3]);
  expect(await field(api, 'Max Index', [4, 5, 6])).toEqual([9, 9, 9]);
  expect(await field(api, 'Max Regen', [4, 5, 6])).toEqual([4, 4, 4]);
  expect(await field(api, 'Max Regen', [1, 2, 3])).toEqual([0, 0, 0]);

  await bar.set('Room type', async (form) => {
    await form.locator('select').selectOption('3');
  });
  await world.saved('Set room type on 3 rooms');
  expect(await field(api, 'Type')).toEqual([0, 0, 0, 3, 3, 3]);

  // one undo takes back the room type alone, the next the monsters
  await app.undoKey();
  await expect.poll(() => field(api, 'Type')).toEqual([0, 0, 0, 0, 0, 0]);
  expect(await field(api, 'Max Regen', [4, 5, 6])).toEqual([4, 4, 4]);
  await app.undoKey();
  await expect.poll(() => field(api, 'Max Regen')).toEqual([0, 0, 0, 0, 0, 0]);
});

test('the wand picks the rooms joined to one in its colour', async ({ page, api }) => {
  // 1, 2 and 4 pitch black, the rest lit: by light, 1's colour reaches 2 and 4 alone
  const { world, bar } = await grid(page, api, (n) => ({ Light: [1, 2, 4].includes(n) ? -250 : 0 }));
  await page.getByRole('radiogroup', { name: 'Colour rooms by' }).getByRole('radio', { name: 'Light' }).click();
  await bar.tool('Wand');
  await world.click(1);
  await bar.expectPicked(3);
  await expect(bar.shared('Light')).toHaveText(/pitch black$/i);
  // the others are another colour: the wand on 6 picks 3, 5 and 6
  await world.click(6);
  await bar.expectPicked(3);
  await expect(bar.shared('Light')).toHaveText(/regular light$/i);
  // Ctrl+A picks the whole map
  await world.keys('ControlOrMeta+a');
  await bar.expectPicked(6);
  await expect(bar.shared('Light')).toHaveText('Mixed');
});

test('the brush picks the rooms a stroke goes over', async ({ page, api }) => {
  const { world, bar } = await grid(page, api);
  await bar.tool('Brush');
  // the smallest brush, one room across
  for (let i = 0; i < 6; i++) await world.keys('[');
  await expect(bar.root.locator('.size .n')).toHaveText('1');
  const [p1, p3] = [await world.roomAt(1), await world.roomAt(3)];
  await world.drag([p1!, p3!], 12);
  await bar.expectPicked(3);
  await expect(bar.shared('Name')).toHaveText('Mixed');
});

test('a stroke of Paint sets the light of the rooms it goes over: one save a stroke', async ({ page, api, app }) => {
  const { world, bar } = await grid(page, api);
  await bar.tool('Paint');
  await bar.paintField('Light');
  await bar.paintLight(-250);
  for (let i = 0; i < 6; i++) await world.keys('[');
  const steps = (await api.history()).steps.length;

  await world.drag([(await world.roomAt(4))!, (await world.roomAt(6))!], 12);
  await world.saved(/^Painted light \(-250, pitch black\) on 3 rooms/);
  expect(await field(api, 'Light')).toEqual([0, 0, 0, -250, -250, -250]);
  expect((await api.history()).steps.length).toBe(steps + 1);

  // a click is a stroke of one room
  await bar.paintLight(200);
  await world.click(2);
  await world.saved(/^Painted light \(200, daylight\) on room 30\/2/);
  expect(await field(api, 'Light')).toEqual([0, 200, 0, -250, -250, -250]);
  expect((await api.history()).steps.length).toBe(steps + 2);

  // one undo takes back the last stroke alone
  await app.undoKey();
  await expect.poll(() => field(api, 'Light')).toEqual([0, 0, 0, -250, -250, -250]);
});

test('with rooms picked, Paint goes on those rooms only', async ({ page, api }) => {
  const { world, bar } = await grid(page, api);
  await world.drag(await around(world, 1, 2));
  await bar.expectPicked(2);
  await bar.tool('Paint');
  await expect(bar.root.getByText('Only the 2 rooms picked take paint')).toBeVisible();
  await bar.paintField('Light');
  await bar.paintLight(-125);
  for (let i = 0; i < 6; i++) await world.keys('[');
  // a stroke along the top row: 3 is not picked, so it keeps its light
  await world.drag([(await world.roomAt(1))!, (await world.roomAt(3))!], 12);
  await world.saved(/^Painted light .* on 2 rooms/);
  expect(await field(api, 'Light')).toEqual([-125, -125, 0, 0, 0, 0]);
});

test('a description is set on the rooms picked, painted from a room, and the map is coloured by it', async ({ page, api, app }) => {
  const road = (n: number) => (n <= 3 ? { 'Desc 0': 'A dusty road.', 'Desc 1': 'Carts pass.' } : {});
  const { world, bar } = await grid(page, api, road);
  const desc = (rooms = ALL) => Promise.all(rooms.map(async (n) => { const v = (await api.row('Rooms', [M, n])).values; return [0, 1, 2].map((i) => String(v[`Desc ${i}`] ?? '').trim()).join('|'); }));

  // the legend tells the road from rooms with none
  await page.getByRole('radiogroup', { name: 'Colour rooms by' }).getByRole('radio', { name: 'Description' }).click();
  const legend = page.locator('.legend');
  await expect(legend).toContainText('Grid 1: A dusty road.');
  await expect(legend).toContainText('No description');

  // the rooms picked share no description: the box starts empty, and the one typed goes on them all
  await world.drag(await around(world, 4, 5));
  await bar.expectPicked(2);
  await bar.set('Description', async (form) => {
    const box = form.locator('textarea');
    await expect(box).toHaveValue('');
    await box.fill('A quiet glade.\nBirds sing.');
  });
  await world.saved(/^Set description on 2 rooms/);
  expect(await desc()).toEqual(['A dusty road.|Carts pass.|', 'A dusty road.|Carts pass.|', 'A dusty road.|Carts pass.|', 'A quiet glade.|Birds sing.|', 'A quiet glade.|Birds sing.|', '||']);
  await expect(legend).toContainText('Grid 4: A quiet glade.');
  // names stay
  expect((await api.row('Rooms', [M, 4])).values.Name).toMatch(/^Grid 4/);

  // two rooms that share one: the box starts with it
  await world.drag(await around(world, 1, 2));
  await bar.expectPicked(2);
  await bar.setter('Description').locator('button.row').click();
  await expect(bar.setter('Description').locator('textarea')).toHaveValue('A dusty road.\nCarts pass.');
  await bar.setter('Description').getByRole('button', { name: 'Cancel' }).click();
  await bar.root.getByRole('button', { name: 'Clear' }).click();

  // Paint takes the road's description from room 1 and puts it on room 6
  await bar.tool('Paint');
  await bar.paintField('Description');
  await bar.root.getByRole('button', { name: 'Take from a room' }).click();
  await world.click(1);
  await expect(bar.root.locator('.edit.paint')).toContainText('A dusty road.');
  for (let i = 0; i < 6; i++) await world.keys('[');
  await world.click(6);
  await world.saved(/^Painted description .* on room 30\/6/);
  expect((await desc([6]))[0]).toBe('A dusty road.|Carts pass.|');

  // one undo takes the paint back
  await app.undoKey();
  await expect.poll(async () => (await desc([6]))[0]).toBe('||');
});

test("a room's card says which rooms read the same, and changes the description on them all at once", async ({ page, api, app }) => {
  await seedGrid(new MapApi(api), M, 3, 2, (n) => (n <= 3 ? { 'Desc 0': 'A dusty road.', 'Desc 1': 'Carts pass.' } : {}));
  const desc = (rooms = ALL) => Promise.all(rooms.map(async (n) => { const v = (await api.row('Rooms', [M, n])).values; return [0, 1].map((i) => String(v[`Desc ${i}`] ?? '').trim()).join('|'); }));
  await app.record('Rooms', [M, 2]);
  const same = page.locator('.same').filter({ hasText: 'read the same' });
  await expect(same).toContainText('2 other rooms on map 30 read the same');
  await expect(same).toContainText('The text above changes this room alone.');

  await same.getByRole('button', { name: 'Change all 3 together' }).click();
  const box = page.getByRole('textbox', { name: 'The description of all 3 rooms' });
  await expect(box).toHaveValue('A dusty road.\nCarts pass.');
  await box.fill('A muddy track.\nPuddles everywhere.');
  await page.getByRole('button', { name: 'Save on all 3 rooms' }).click();
  await expect(app.toast('Changed the description of 3 rooms on map 30')).toBeVisible();
  expect(await desc()).toEqual(['A muddy track.|Puddles everywhere.', 'A muddy track.|Puddles everywhere.', 'A muddy track.|Puddles everywhere.', '|', '|', '|']);

  // one undo puts the road back on all three
  await app.undoKey();
  await expect.poll(() => desc([1, 2, 3])).toEqual(['A dusty road.|Carts pass.', 'A dusty road.|Carts pass.', 'A dusty road.|Carts pass.']);
});

test('"Every other room" keeps every other room picked along the exits, to make them lairs', async ({ page, api }) => {
  // a corridor 1-2-3-4-5 west to east
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await seedGrid(maps, M, 5, 1);
  await world.open(M);
  const bar = new PickBar(page, world);
  await bar.open();
  await world.keys('ControlOrMeta+a');
  await bar.expectPicked(5);
  await bar.root.getByRole('button', { name: 'Every other room' }).click();
  await bar.expectPicked(2);
  await bar.set('Room type', async (form) => {
    await form.locator('select').selectOption('3');
  });
  await world.saved('Set room type on 2 rooms');
  expect(await field(api, 'Type', [1, 2, 3, 4, 5])).toEqual([0, 3, 0, 3, 0]);
});
