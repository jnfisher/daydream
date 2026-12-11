// Build mode's "New rooms" choice: a seed room that new rooms copy, or blank rooms, instead of
// a copy of the room they are dug from (which, on a fresh area, is whatever room the build
// started at: the Town Gate, often). Checked through the API, not only on the screen.
import { expect, test } from '../harness/fixtures';
import { DIR, MapApi, WorldMap } from '../harness/map';
import { StampDrawer } from '../harness/map-stamps';

test.use({ reducedMotion: 'reduce', viewport: { width: 1600, height: 1000 } });

const M = 30;

test('new rooms copy the room dug from, a seed room, or nothing', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await maps.seed(M, [{ room: 1, name: 'Town Gate', values: { 'Mon Type': 2, 'Max Index': 5, Light: 5 } }]);
  await world.open(M, 1);
  await world.setBuilding(true);
  const choice = page.getByRole('combobox', { name: 'New rooms' });
  await expect(choice).toHaveValue('from');
  const room = async (n: number) => (await api.row('Rooms', [M, n])).values;

  // blank: a room to set up, not another Town Gate
  await choice.selectOption('blank');
  await world.go(DIR.E);
  await world.saved(`Dug room ${M}/2 east of`);
  expect((await room(2))['Name']).toBe('New room');
  expect((await room(2))['Mon Type']).toBe(0);
  expect((await room(2))['Light']).toBe(0);
  expect(await maps.exit(M, 2, DIR.W)).toBe(1);
  await world.expectSelected(2);

  // set it up, then make it the seed: every room dug after copies it
  await world.keys('Enter');
  const field = world.nameField(M, 2);
  await field.fill('Dark forest');
  await field.press('Enter');
  await world.saved(`Named room ${M}/2 “Dark forest”`);
  await api.save('Rooms', [M, 2], { 'Mon Type': 4, 'Min Index': 10, 'Max Index': 14 });
  await choice.selectOption('pin');
  await expect(choice).toHaveValue('seed');
  await expect(choice.locator('option:checked')).toContainText('Dark forest');

  await world.go(DIR.S, 2);
  await world.saved(/^Dug 2 rooms south/);
  for (const n of [3, 4]) {
    expect((await room(n))['Name']).toBe('Dark forest');
    expect((await room(n))['Mon Type']).toBe(4);
    expect((await room(n))['Max Index']).toBe(14);
  }
  // digging from the Town Gate still copies the seed
  await world.open(M, 1);
  await world.setBuilding(true);
  await world.go(DIR.N);
  await world.saved(`Dug room ${M}/5 north of`);
  expect((await room(5))['Name']).toBe('Dark forest');

  // back to the old way: a copy of the room dug from
  await choice.selectOption('from');
  await world.go(DIR.N);
  await world.saved(`Dug room ${M}/6 north of`);
  expect((await room(6))['Name']).toBe('Dark forest');
  await world.open(M, 1);
  await world.setBuilding(true);
  await world.go(DIR.W);
  await world.saved(`Dug room ${M}/7 west of`);
  expect((await room(7))['Name']).toBe('Town Gate');
});

test('a stamp joined onto the Town Gate makes blank rooms when asked, not Town Gates', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await maps.seed(M, [
    { room: 1, name: 'Town Gate' },
    { room: 2, name: 'Dark forest', exits: { [DIR.S]: 1 } },
  ]);
  await world.open(M, 1);
  const at = (await world.place(1))!;
  // without a seed, a stamp landing on the gate copies the gate
  const drawer = new StampDrawer(page, world);
  await drawer.open();
  await drawer.pick('Corridor');
  await expect(page.getByRole('combobox', { name: 'New rooms' })).toHaveValue('from');
  await page.getByRole('combobox', { name: 'New rooms' }).selectOption('blank');
  await drawer.putAt(at.x, at.y);
  await world.saved(/^Stamped a corridor: 4 rooms 30\/3–6/);
  for (const n of [3, 4, 5, 6]) expect((await api.row('Rooms', [M, n])).values['Name']).toBe('New room');
  expect((await api.row('Rooms', [M, 1])).values['Name']).toBe('Town Gate');
});
