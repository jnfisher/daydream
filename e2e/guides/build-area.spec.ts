// docs/how-to/build-area.md: a new forest off the edge of the world, from a seed room, with a
// stamp, lairs in every other room, and an entrance. Built on map 30 (the stock world leaves it
// empty), from a road room put there first, so the pictures show only the new area.
import { expect, test } from '../harness/fixtures';
import { DIR, MapApi, WorldMap } from '../harness/map';
import { PickBar } from '../harness/map-select';
import { StampDrawer } from '../harness/map-stamps';
import { bbs, openBbs, shot } from './shots';

test.use({ worldOptions: bbs, reducedMotion: 'reduce' });

const M = 30;
const FOREST = [
  'Tall pines crowd close on every side, their branches knitting a roof',
  'overhead that lets only a little light through. The ground is soft with',
  'fallen needles, and somewhere deeper in the wood something moves.',
];

test('build a new area', async ({ page, api, world: w }) => {
  const hide = w.dir;
  await openBbs(api);
  const maps = new MapApi(api);
  await maps.seed(M, [{ room: 1, name: 'Eastern Road', values: { Light: 5 } }]);
  const world = new WorldMap(page);
  await world.open(M, 1);
  await world.setBuilding(false);
  await shot(page, 'area-1-start', { mark: world.buildButton, hide });

  await world.setBuilding(true);
  const choice = page.getByRole('combobox', { name: 'New rooms' });
  await choice.selectOption('blank');
  await shot(page, 'area-2-blank', { mark: choice, hide });

  await world.go(DIR.E);
  await world.saved(`Dug room ${M}/2 east of`);
  await world.keys('Enter');
  const field = world.nameField(M, 2);
  await field.fill('Dark Forest');
  await field.press('Enter');
  await world.saved('Named room');
  const desc: Record<string, string> = {};
  FOREST.forEach((line, i) => (desc[`Desc ${i}`] = line));
  await api.save('Rooms', [M, 2], { ...desc, Light: -50 });
  await world.open(M, 2);
  await world.setBuilding(true);
  await shot(page, 'area-3-seed-room', { mark: world.inspector, hide });

  await choice.selectOption('pin');
  await expect(choice.locator('option:checked')).toContainText('Dark Forest');
  await shot(page, 'area-4-pin', { mark: choice, hide });

  await world.go(DIR.E, 4);
  await world.saved(/^Dug 4 rooms east/);
  await shot(page, 'area-5-line', { mark: choice, hide });

  const drawer = new StampDrawer(page, world);
  await drawer.open();
  await drawer.pick('Forest patch');
  const at = (await world.place(4))!;
  const p = await world.cellAt(at.x, at.y + 1);
  await page.mouse.move(p.x - 30, p.y - 30);
  await page.mouse.move(p.x, p.y, { steps: 4 });
  await expect(drawer.said).toContainText('Here:');
  await shot(page, 'area-6-stamp', { mark: drawer.shape('Forest patch'), hide });
  await page.mouse.click(p.x, p.y);
  await world.saved(/^Stamped a forest patch/);
  await world.keys('Escape');

  const bar = new PickBar(page, world);
  await world.setBuilding(false);
  await bar.open();
  await world.keys('ControlOrMeta+a');
  await world.click(1, { modifiers: ['Alt'] });
  const every = bar.root.getByRole('button', { name: 'Every other room' });
  await shot(page, 'area-7-picked', { mark: every, hide });
  await every.click();
  await shot(page, 'area-8-every-other', { mark: bar.count, hide });

  await bar.set('Monsters', async (form) => {
    // Group 5 (Mon Type 10): the stock Darkwood Forest's wild dogs, spiders and goblins
    await form.locator('select').selectOption('10');
    const nums = form.locator('input.num');
    await nums.nth(0).fill('1');
    await nums.nth(1).fill('5');
    await nums.nth(2).fill('2');
  });
  await world.saved(/^Set monsters on/);
  await bar.set('Room type', async (form) => {
    await form.locator('select').selectOption('3');
  });
  await world.saved(/^Set room type on/);
  // no two lairs next door
  const top = await maps.top(M);
  const lairs = new Set<number>();
  const rooms = [];
  for (let n = 1; n <= top; n++) {
    const r = await maps.room(M, n);
    if (r) rooms.push(r);
    if (r?.room_type === 3) lairs.add(n);
  }
  expect(lairs.size).toBeGreaterThan(3);
  for (const r of rooms) if (lairs.has(r.room)) for (const e of r.exits) expect(lairs.has(e.to), `${r.room} -> ${e.to}`).toBe(false);
  await shot(page, 'area-9-lairs', { mark: [bar.setter('Monsters'), bar.setter('Room type')], hide });
  await world.keys('Escape');
  await world.keys('Escape');

  await world.open(M, 2);
  await world.setBuilding(true);
  await world.keys('Enter');
  await world.nameField(M, 2).fill('Edge of the Dark Forest');
  await world.nameField(M, 2).press('Enter');
  await world.saved('Named room');
  await world.setBuilding(false);
  await shot(page, 'area-10-entrance', { mark: world.inspector, hide });

  await world.keys('p');
  await page.waitForTimeout(800);
  await world.keys('ArrowRight');
  await page.waitForTimeout(800);
  await shot(page, 'area-11-walk', { hide });
});
