// What a room spawns, in words: the room card's "What spawns here" and the same at the top of
// the card beside the map, each monster a link with its chance, and the (i) beside a field
// that says what it means. Stock 1.11p's Town Square (1/224) is a lair of guards with
// Mayor Godfrey as its Perm NPC and Sheriff Lionheart one of a kind among them.
import { expect, test } from '../harness/fixtures';
import { WorldMap } from '../harness/map';
import { FieldHelp, Inspector, RoomSpawnsView } from '../harness/places';

const SQUARE = [1, 224] as const;

interface Pool {
  type: number;
  regen: number;
  min: number;
  max: number;
  perm: { name: string } | null;
  pool: { number: number; name: string; index: number; chance: number; limit: number }[];
}
const spawnsOf = async (api: { get: (path: string) => Promise<unknown> }, map: number, room: number) =>
  (await api.get(`/api/room-spawns?map=${map}&room=${room}`)) as Pool;

test('the API lists a lair\'s monsters with chances that add up', async ({ api }) => {
  const s = await spawnsOf(api, ...SQUARE);
  expect(s.type).toBe(3);
  expect(s.perm?.name).toBe('Mayor Godfrey');
  expect(s.pool.length).toBeGreaterThan(1);
  // the group's monsters within its Index range, in number order
  for (const m of s.pool) expect(m.index >= s.min && m.index <= s.max, m.name).toBe(true);
  expect(s.pool.map((m) => m.number)).toEqual([...s.pool.map((m) => m.number)].sort((a, b) => a - b));
  expect(s.pool.reduce((a, m) => a + m.chance, 0)).toBeCloseTo(1, 6);
  expect(s.pool.find((m) => m.name === 'Sheriff Lionheart')?.limit).toBe(1);
});

test('a room card says what spawns there, each monster a link', async ({ app, api, page }) => {
  const s = await spawnsOf(api, ...SQUARE);
  const card = await app.record('Rooms', [...SQUARE]);
  const spawns = new RoomSpawnsView(card.root);
  await expect(spawns.root).toContainText('A lair:');
  await expect(spawns.root).toContainText(`fills up to ${s.regen} monsters at once`);
  await expect(spawns.root).toContainText('Always here: Mayor Godfrey');
  await expect(spawns.rows).toHaveCount(s.pool.length);
  let total = 0;
  for (const m of s.pool) {
    await expect(spawns.row(m.name)).toContainText(String(m.index));
    total += await spawns.chance(m.name);
  }
  // rounded percentages: within a point or two of the whole
  expect(Math.abs(total - 100)).toBeLessThanOrEqual(s.pool.length);
  await expect(spawns.row('Sheriff Lionheart')).toContainText('One of a kind: back about an hour after it is killed');
  // a monster's name opens it beside the page
  await spawns.table.getByRole('button', { name: 'Sheriff Lionheart', exact: true }).click();
  await expect(new Inspector(page).title).toHaveText('Sheriff Lionheart');
});

test('the card follows a saved change to the spawn fields, and says when it is not saved yet', async ({ app, page }) => {
  const card = await app.record('Rooms', [...SQUARE]);
  const spawns = new RoomSpawnsView(card.root);
  await expect(spawns.row('Sheriff Lionheart')).toHaveCount(1);
  await card.set('Max Index', 1);
  await expect(spawns.root).toContainText('As saved');
  await card.save();
  await expect(spawns.root).not.toContainText('As saved');
  // only index 1 is left: the guardsman, every time
  await expect(spawns.rows).toHaveCount(1);
  await expect(spawns.row('guardsman')).toContainText('100%');
  await card.set('Max Regen', 0);
  await card.save();
  await expect(spawns.root).toContainText('Max Regen is 0, so no monster spawns here.');
  await expect(spawns.table).toHaveCount(0);
  await expect(page.getByText('Always here: Mayor Godfrey')).toBeVisible();
});

test('a room nothing spawns in has no "What spawns here"', async ({ app, api }) => {
  // Town Gates, made a plain room with no Max Regen and no Perm NPC
  await api.save('Rooms', [1, 1], { Type: 0, 'Max Regen': 0, 'Perm NPC': 0, 'Max Area': 0 });
  const card = await app.record('Rooms', [1, 1]);
  await expect(card.root.getByRole('heading', { name: 'Exits' })).toBeVisible();
  await expect(card.root.getByRole('heading', { name: 'What spawns here' })).toHaveCount(0);
});

test('a room with a control room says whose cap it counts toward', async ({ app, api }) => {
  const s = (await api.get('/api/room-spawns?map=1&room=64')) as Pool & { control: { room: number; name: string; max_area: number } };
  expect(s.control.room).toBe(65);
  const card = await app.record('Rooms', [1, 64]);
  const spawns = new RoomSpawnsView(card.root);
  await expect(spawns.root).toContainText(`Its spawns count toward the cap of ${s.control.name} (Control Room 1/65): at most ${s.control.max_area} monsters`);
  const control = await app.record('Rooms', [1, 65]);
  await expect(new RoomSpawnsView(control.root).root).toContainText(/A control room: at most \d+ monsters spawn across the \d+ rooms of map 1/);
});

test.describe('on the map', () => {
  test.use({ reducedMotion: 'reduce', viewport: { width: 1600, height: 1000 } });

  test('the room card beside the map leads with what spawns there', async ({ page, api }) => {
    const s = await spawnsOf(api, ...SQUARE);
    const world = new WorldMap(page);
    await world.open(...SQUARE);
    const spawns = new RoomSpawnsView(world.inspector);
    await expect(spawns.rows).toHaveCount(s.pool.length);
    await expect(spawns.root).toContainText('Always here: Mayor Godfrey');
    // Max Regen and the rest of the spawn fields up top, without opening the full page
    const facts = world.inspector.getByRole('group', { name: 'Spawn fields' });
    await expect(facts).toContainText(`Max Regen${s.regen}`);
    await expect(facts).toContainText(`Index${s.min}–${s.max}`);
    await spawns.table.getByRole('button', { name: 'guardsman', exact: true }).click();
    const card = new Inspector(page);
    await expect(card.title).toHaveText('guardsman');
    await card.root.getByRole('button', { name: /^Back to / }).click();
    await expect(spawns.rows).toHaveCount(s.pool.length);
  });

  test("its fields' (i) say what they mean", async ({ page }) => {
    const world = new WorldMap(page);
    await world.open(...SQUARE);
    await world.inspector.getByRole('tab', { name: 'NPC / Items / Coins' }).click();
    const help = new FieldHelp(world.inspector, 'Max Regen');
    await help.button.click();
    await expect(help.pop).toBeVisible();
    await expect(help.pop).toContainText('The most monsters the room holds before it stops spawning');
  });
});

test.describe('field help', () => {
  test('the (i) opens on hover and on a click, and Escape closes it', async ({ app, page }) => {
    const card = await app.record('Rooms', [...SQUARE]);
    for (const [label, says] of [
      ['Monster Type', 'The monster group this room spawns from'],
      ['Min Index', 'The lowest monster Index'],
      ['Max Index', 'The highest monster Index'],
      ['Max Regen', 'The most monsters the room holds'],
      ['Light', 'How lit the room is'],
    ] as const) {
      const help = new FieldHelp(card.root, label);
      await help.button.click();
      await expect(help.pop).toBeVisible();
      await expect(help.pop).toContainText(label);
      await expect(help.pop).toContainText(says);
      await page.keyboard.press('Escape');
      await expect(help.pop).toBeHidden();
    }
    // a moment's hover opens it too, and moving away closes it
    const help = new FieldHelp(card.root, 'Max Regen');
    await help.button.hover();
    await expect(help.pop).toBeVisible();
    await expect(help.pop).toContainText('A lair fills right up to it');
    await card.title.hover();
    await expect(help.pop).toBeHidden();
  });

  test('the chance column says how the game picks', async ({ app }) => {
    const card = await app.record('Rooms', [...SQUARE]);
    const help = new FieldHelp(card.root, 'Chance per spawn');
    await help.button.click();
    await expect(help.pop).toContainText('walks these monsters in number order');
  });
});
