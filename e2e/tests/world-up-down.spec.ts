// Building up and down from the World map: Build mode's up and down marks beside the room
// selected, and a stamp put a level above or below a room. Built on map 30, which the stock
// world does not use (rooms are put there through the API first); results are checked through
// the API.
import { expect, test } from '../harness/fixtures';
import { DIR, MapApi, WorldMap } from '../harness/map';
import { Lift } from '../harness/map-levels';
import { StampDrawer } from '../harness/map-stamps';

test.use({ reducedMotion: 'reduce', viewport: { width: 1600, height: 1000 } });

const M = 30;

test('Build mode marks a way up and down beside the room selected: a click digs a room a level up', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await maps.seed(M, [
    { room: 1, name: 'Hall', exits: { [DIR.E]: 2 } },
    { room: 2, name: 'Yard', exits: { [DIR.W]: 1 } },
  ]);
  await world.open(M, 1);
  await world.setBuilding(true);
  await expect(page.locator('.map-hint')).toContainText('up, down');
  // the up mark sits on the room's left edge, above its middle (scene.ts riseSpot)
  const r = (await world.roomAt(1))!;
  const z = r.half / (0.34 * 28);
  const rad = Math.max(6.5, 0.16 * 28 * z);
  const at = { x: r.x - r.half - 1, y: r.y - Math.max(r.half * 0.48, rad + 1) };
  await page.mouse.move(at.x, at.y, { steps: 3 });
  await expect(page.getByRole('tooltip')).toContainText('Dig a room up');
  await page.mouse.click(at.x, at.y);
  await world.saved(/Dug room 30\/3 up of Hall/);
  expect(await maps.exit(M, 1, DIR.U)).toBe(3);
  expect(await maps.exit(M, 3, DIR.D)).toBe(1);
  await world.expectSelected(3);
  // a way up now: the map is drawn in levels, the new room a level up
  await expect(new Lift(page).root).toBeVisible();
  await expect.poll(() => world.level()).toBe(1);
});

test('a stamp put Above a room goes on the level above it, its way in joined to the room by up and down', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await maps.seed(M, [
    { room: 1, name: 'Ground Floor', exits: { [DIR.U]: 2, [DIR.E]: 3 } },
    { room: 2, name: 'Upper Floor', exits: { [DIR.D]: 1 } },
    { room: 3, name: 'Side Room', exits: { [DIR.W]: 1 } },
  ]);
  await world.open(M, 1);
  const stamps = new StampDrawer(page, world);
  await stamps.open();
  await stamps.pick('Corridor');
  const where = stamps.root.getByRole('radiogroup', { name: 'Which level' });
  await where.getByRole('radio', { name: /Above/ }).click();
  await expect(where.getByRole('radio', { name: /Above/ })).toHaveAttribute('aria-checked', 'true');
  // aimed at the side room (level 0): a corridor of 5 a level above it
  const side = (await world.roomAt(3))!;
  await page.mouse.move(side.x - 30, side.y - 30);
  await page.mouse.move(side.x, side.y, { steps: 4 });
  await expect(stamps.said).toContainText('a level up from Side Room 30/3');
  await expect(stamps.said).toContainText('5 rooms 30/4–8');
  await page.mouse.click(side.x, side.y);
  await world.saved(/Stamped a corridor a level up from Side Room 30\/3/);
  expect(await maps.exit(M, 3, DIR.U)).toBe(4);
  expect(await maps.exit(M, 4, DIR.D)).toBe(3);
  expect(await maps.exit(M, 4, DIR.E)).toBe(5);
  // its rooms are drawn on level 1, in a row from straight above the side room
  const sidePlace = (await maps.map(M)).level_pins?.['3'];
  const pins = (await maps.map(M)).level_pins ?? {};
  for (let i = 0; i < 5; i++) {
    const p = pins[String(4 + i)];
    expect(p?.[2]).toBe(1);
    if (sidePlace) expect(p?.[0]).toBe(sidePlace[0]! + i);
  }
  // done: back to stamping on the level shown, which is the new one
  await expect(where.getByRole('radio', { name: 'This level' })).toHaveAttribute('aria-checked', 'true');
  await expect.poll(() => world.level()).toBe(1);
});
