// The World map's levels, Walk mode, All maps and the map picker, Renumber from the Workshop,
// and a corridor dragged out in Build mode. Built on map 30, which the stock world does not use
// (rooms are put there through the API first); results are checked through the API.
import { expect, test } from '../harness/fixtures';
import { DIR, MapApi, WorldMap } from '../harness/map';
import { AllMaps, Lift, MapPicker, setLevels, WalkPanel } from '../harness/map-levels';

test.use({ reducedMotion: 'reduce', viewport: { width: 1600, height: 1000 } });

const M = 30;

/** 1 ⇄ 2 up and down, 1 ⇄ 3 east and west: in levels, 2 is a level above 1 and 3. */
async function tower(maps: MapApi) {
  await maps.seed(M, [
    { room: 1, name: 'Ground Floor', exits: { [DIR.U]: 2, [DIR.E]: 3 } },
    { room: 2, name: 'Upper Floor', exits: { [DIR.D]: 1 } },
    { room: 3, name: 'Side Room', exits: { [DIR.W]: 1 } },
  ]);
}

test.describe('levels', () => {
  test('a map with ways up and down is drawn in levels, every level at once; one at a time, the lift and < > change the level', async ({ page, api }) => {
    const world = new WorldMap(page);
    const maps = new MapApi(api);
    await tower(maps);
    await world.open(M, 1);
    const changes = (await api.changes()).length;

    // nobody chose: Up and Down make it a map drawn in levels, and the side file says nothing
    const lift = new Lift(page);
    await expect(lift.root).toBeVisible();
    expect((await maps.file()).maps[String(M)]?.levels).toBeUndefined();
    expect((await maps.map(M)).levels).toBe(true);
    // every level at once: room 2 (up from 1) straight above it, on a sheet of its own
    await expect(lift.all).toHaveAttribute('aria-pressed', 'true');
    const [one, two] = [(await world.place(1))!, (await world.place(2))!];
    expect(two.x).toBe(one.x);
    expect(two.y).toBeLessThan(one.y - 2);
    expect(await world.level()).toBe(0);
    // < > go to the next sheet; the room selected is on its level
    await world.keys('<');
    await expect.poll(() => world.level()).toBe(1);
    await world.keys('>');
    await expect.poll(() => world.level()).toBe(0);

    // one level at a time: room 1 is on level 0, room 2 on level 1
    await lift.all.click();
    await expect(lift.all).toHaveAttribute('aria-pressed', 'false');
    expect(await world.place(1)).not.toBeNull();
    expect(await world.place(2)).toBeNull();

    await lift.up.click();
    await expect.poll(() => world.level()).toBe(1);
    expect(await world.place(2)).not.toBeNull();
    expect(await world.place(1)).toBeNull();
    await expect(lift.picker).toHaveAccessibleName(/^Level \+?1:/);
    await expect(lift.up).toBeDisabled();
    await lift.down.click();
    await expect.poll(() => world.level()).toBe(0);

    await world.keys('<');
    await expect.poll(() => world.level()).toBe(1);
    await world.keys('>');
    await expect.poll(() => world.level()).toBe(0);

    // walking Up in levels goes to the level above
    await world.go(DIR.U);
    await world.expectSelected(2);
    await expect.poll(() => world.level()).toBe(1);

    // drawn flat, as chosen: the side file keeps the choice, the game is as it was
    await setLevels(page, false);
    await expect(world.toast(`Map ${M} is drawn flat again`)).toBeVisible();
    await expect.poll(async () => (await maps.file()).maps[String(M)]?.levels).toBe(false);
    await expect(lift.root).toBeHidden();
    expect((await api.changes()).length).toBe(changes);
    // and Ctrl+Z draws it in levels again
    await world.keys('ControlOrMeta+z');
    await expect(lift.root).toBeVisible();
  });

  test('a room moved in levels keeps its level in level_pins, the flat places apart', async ({ page, api }) => {
    const world = new WorldMap(page);
    const maps = new MapApi(api);
    await tower(maps);
    await world.open(M, 2);
    await world.setBuilding(true);
    await expect.poll(() => world.level()).toBe(1);
    // every level at once: room 2 is moved on its own level's sheet, where that level has it
    await world.keys('Shift+ArrowRight');
    await world.saved(/^Moved /);
    await expect.poll(async () => (await maps.file()).maps[String(M)]?.level_pins?.['2']).toEqual([1, 0, 1]);
    await expect.poll(async () => (await maps.file()).maps[String(M)]?.levels).toBe(true);
    // flat, nothing was moved by hand
    expect(Object.keys((await maps.file()).maps[String(M)]?.pins ?? {})).toEqual([]);
    const m = await maps.map(M);
    expect(m.levels).toBe(true);
    expect(m.level_pins?.['2']).toEqual([1, 0, 1]);
  });

  test('digging Up in levels makes a room on the level above', async ({ page, api }) => {
    const world = new WorldMap(page);
    const maps = new MapApi(api);
    await maps.seed(M, [{ room: 1, name: 'Cellar' }]);
    await world.open(M, 1);
    // no way up or down yet: drawn flat
    await expect(new Lift(page).root).toBeHidden();
    await setLevels(page, true);
    await world.setBuilding(true);
    await world.go(DIR.U);
    await world.saved(`Dug room ${M}/2 `);
    expect(await maps.exit(M, 1, DIR.U)).toBe(2);
    expect(await maps.exit(M, 2, DIR.D)).toBe(1);
    await world.expectSelected(2);
    await expect.poll(() => world.level()).toBe(1);
    // every level at once: the new room is straight above the cellar
    const [one, two] = [(await world.place(1))!, (await world.place(2))!];
    expect(two.x).toBe(one.x);
    expect(two.y).toBeLessThan(one.y - 2);
  });
});

test.describe('Walk mode', () => {
  test('P walks a pretend player through the exits; Esc goes back to editing where it got to', async ({ page, api }) => {
    const world = new WorldMap(page);
    const maps = new MapApi(api);
    await maps.seed(M, [
      { room: 1, name: 'Cold Cellar', exits: { [DIR.E]: 2 } },
      { room: 2, name: 'Dusty Pantry', exits: { [DIR.W]: 1 } },
    ]);
    await world.open(M, 1);
    const changes = await api.changes();

    await world.keys('p');
    const walk = new WalkPanel(page);
    await expect(walk.log).toBeVisible();
    await expect(walk.log).toContainText('Cold Cellar');

    await world.go(DIR.E);
    await expect(walk.log).toContainText('Dusty Pantry');
    await world.expectSelected(2);

    await world.go(DIR.N);
    await expect(walk.log).toContainText('There is no exit in that direction!');
    await world.expectSelected(2);

    // a playtest writes nothing
    expect(await api.changes()).toEqual(changes);

    await world.keys('Escape');
    await expect(walk.root).toBeHidden();
    await world.expectSelected(2);
    await expect(world.inspector).toContainText('Dusty Pantry');
  });

  test('a room clicked while walking puts the player there', async ({ page, api }) => {
    const world = new WorldMap(page);
    const maps = new MapApi(api);
    await maps.seed(M, [
      { room: 1, name: 'Cold Cellar', exits: { [DIR.E]: 2 } },
      { room: 2, name: 'Dusty Pantry', exits: { [DIR.W]: 1, [DIR.E]: 3 } },
      { room: 3, name: 'Wine Store', exits: { [DIR.W]: 2 } },
    ]);
    await world.open(M, 1);
    await world.keys('p');
    const walk = new WalkPanel(page);
    await expect(walk.log).toContainText('Cold Cellar');
    await world.click(3);
    await expect(walk.log).toContainText('Wine Store');
    await world.expectSelected(3);
    await walk.close.click();
    await expect(walk.root).toBeHidden();
  });
});

test.describe('maps', () => {
  test('the map picker finds a map and opens it; Back returns', async ({ page }) => {
    const world = new WorldMap(page);
    await world.open(1, 1);
    const picker = new MapPicker(page);
    await picker.open();
    await expect(picker.map(1)).toBeVisible();
    await picker.find.fill('4');
    await expect(picker.map(1)).toBeHidden();
    await picker.map(4).click();
    await expect(world.canvas).toHaveAttribute('aria-label', /^Map 4 of/);
    await expect(picker.trigger).toContainText('Map 4');
    await expect(picker.trigger).toContainText('3 rooms');

    await page.getByRole('button', { name: 'Map 1', exact: true }).click();
    await expect(world.canvas).toHaveAttribute('aria-label', /^Map 1 of/);
    await world.expectSelected(1);
  });

  test('W shows every map as a disc; a disc opens its map', async ({ page, api }) => {
    const world = new WorldMap(page);
    await world.open(1, 1);
    await world.keys('w');
    const all = new AllMaps(page);
    await expect(all.root).toBeVisible();
    const { maps } = await new MapApi(api).map(1);
    for (const [m] of maps) await expect(all.disc(m)).toHaveCount(1);
    await expect(all.disc(1)).toHaveAccessibleName(/open now/);

    await all.disc(5).click();
    await expect(all.root).toBeHidden();
    await expect(world.canvas).toHaveAttribute('aria-label', /^Map 5 of/);

    // W again, and W back into the map
    await world.keys('w');
    await expect(all.root).toBeVisible();
    await world.keys('w');
    await expect(all.root).toBeHidden();
    await expect(world.canvas).toHaveAttribute('aria-label', /^Map 5 of/);
  });
});

test('Renumber moves a room to a new number, and the exits into it follow', async ({ page, api, app }) => {
  const maps = new MapApi(api);
  await maps.seed(M, [
    { room: 1, name: 'Hall', exits: { [DIR.E]: 2 } },
    { room: 2, name: 'Study', exits: { [DIR.W]: 1 } },
  ]);
  await app.goto(`#/workshop/renumber/rooms/${M}/2`);
  await expect(page.getByRole('textbox', { name: 'Map', exact: true })).toHaveValue(String(M));
  await expect(page.getByRole('textbox', { name: 'First number to move' })).toHaveValue('2');
  await page.getByRole('textbox', { name: 'New first number' }).fill('50');
  const go = page.getByRole('button', { name: /^Apply to \d+ rooms?$/ });
  await expect(go).toBeEnabled({ timeout: 15_000 });
  await go.click();
  await expect(app.toast(/^Renumbered /)).toBeVisible();

  expect(await api.rowIfAny('Rooms', [M, 2])).toBeNull();
  expect((await api.row('Rooms', [M, 50])).values['Name']).toBe('Study');
  expect(await maps.exit(M, 1, DIR.E)).toBe(50);
  expect(await maps.exit(M, 50, DIR.W)).toBe(1);

  // its toast's Undo takes it all back
  await app.toast(/^Renumbered /).getByRole('button', { name: 'Undo' }).click();
  await expect.poll(async () => !!(await api.rowIfAny('Rooms', [M, 2]))).toBe(true);
  expect(await api.rowIfAny('Rooms', [M, 50])).toBeNull();
  expect(await maps.exit(M, 1, DIR.E)).toBe(2);
});

test('a corridor dragged out of the selected room in Build mode digs a line of rooms', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await maps.seed(M, [{ room: 1, name: 'Seed Room' }]);
  await world.open(M, 1);
  await world.setBuilding(true);
  const p = (await world.place(1))!;
  // press on the free cell east of the room (its dig mark) and drag three cells along
  const a = await world.cellAt(p.x + 1, p.y);
  const b = await world.cellAt(p.x + 3, p.y);
  await world.drag([a, b], 10);
  await world.saved(/^Dug 3 rooms east of /);
  expect(await maps.exit(M, 1, DIR.E)).toBe(2);
  expect(await maps.exit(M, 2, DIR.E)).toBe(3);
  expect(await maps.exit(M, 3, DIR.E)).toBe(4);
  expect(await maps.exit(M, 4, DIR.W)).toBe(3);
  await world.expectSelected(4);
});

test('a room dragged to a free cell in Build mode is moved there', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await maps.seed(M, [
    { room: 1, exits: { [DIR.E]: 2 } },
    { room: 2, exits: { [DIR.W]: 1 } },
  ]);
  await world.open(M, 1);
  await world.setBuilding(true);
  const p = (await world.place(2))!;
  const from = (await world.roomAt(2))!;
  const to = await world.cellAt(p.x, p.y + 2);
  await world.drag([from, to], 10);
  await world.saved(/^Moved /);
  await expect.poll(async () => (await maps.file()).maps[String(M)]?.pins?.['2']).toEqual([p.x, p.y + 2]);
  expect(await maps.exit(M, 1, DIR.E)).toBe(2);
});
