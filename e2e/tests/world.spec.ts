// The World map's Build mode: digging, lines, naming, joining, moving rooms by hand, and undo.
// Most tests build on map 30, which the stock world does not use: a few rooms are put there
// through the API first, so every cell around them is free. Every edit is checked through the
// API (the Rooms records and the map's side file), not only on the screen.
import { expect, test } from '../harness/fixtures';
import { DIR, MapApi, OPPOSITE, WorldMap } from '../harness/map';

test.use({ reducedMotion: 'reduce', viewport: { width: 1600, height: 1000 } });

const M = 30;

/** Map 30 with one room, open in Build mode on it. */
async function oneRoom(world: WorldMap, maps: MapApi) {
  await maps.seed(M, [{ room: 1, name: 'Seed Room' }]);
  await world.open(M, 1);
  await world.setBuilding(true);
}

const newRooms = async (maps: MapApi, after: number) =>
  (await maps.map(M)).rooms
    .filter((r) => r.room > after)
    .map((r) => r.room)
    .sort((a, b) => a - b);

test('digging a room makes it with an exit each way', async ({ page, api, app }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await oneRoom(world, maps);
  await app.changes.expectCount(1);

  await world.go(DIR.E);
  await world.saved(`Dug room ${M}/2 east of`);
  expect(await maps.exit(M, 1, DIR.E)).toBe(2);
  expect(await maps.exit(M, 2, DIR.W)).toBe(1);
  // the new room is selected, drawn east of the room it came from
  await world.expectSelected(2);
  const [a, b] = [await world.place(1), await world.place(2)];
  expect([b!.x - a!.x, b!.y - a!.y]).toEqual([1, 0]);
  await app.changes.expectCount(2);

  // the diagonals dig too (the number pad's corners)
  await world.go(DIR.SE);
  await world.saved(`Dug room ${M}/3 southeast of`);
  expect(await maps.exit(M, 2, DIR.SE)).toBe(3);
  expect(await maps.exit(M, 3, DIR.NW)).toBe(2);
});

test('a count before the key digs a line of rooms, and "." digs it again', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await oneRoom(world, maps);

  await world.go(DIR.S, 3);
  await world.saved(/^Dug 3 rooms south/);
  let made = await newRooms(maps, 1);
  expect(made).toEqual([2, 3, 4]);
  // a chain: 1 → 2 → 3 → 4, and back
  let at = 1;
  for (const n of made) {
    expect(await maps.exit(M, at, DIR.S)).toBe(n);
    expect(await maps.exit(M, n, DIR.N)).toBe(at);
    at = n;
  }
  await world.expectSelected(4);

  await world.keys('.');
  await expect.poll(async () => (await newRooms(maps, 1)).length).toBe(6);
  made = await newRooms(maps, 1);
  expect(await maps.exit(M, 4, DIR.S)).toBe(made[3]);
  await world.expectSelected(made[5]!);
});

test('Up and Down dig rooms too', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await oneRoom(world, maps);
  await world.go(DIR.U);
  await world.saved(`Dug room ${M}/2 `);
  expect(await maps.exit(M, 1, DIR.U)).toBe(2);
  expect(await maps.exit(M, 2, DIR.D)).toBe(1);
});

test('Enter names the selected room; Esc leaves it as it was', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await oneRoom(world, maps);
  await world.go(DIR.N);
  await world.saved('Dug room');
  await world.expectSelected(2);

  await world.keys('Enter');
  const field = world.nameField(M, 2);
  await expect(field).toBeFocused();
  await field.fill('Lantern Hall');
  await field.press('Enter');
  await world.saved(`Named room ${M}/2 “Lantern Hall”`);
  expect((await api.row('Rooms', [M, 2])).values['Name']).toBe('Lantern Hall');

  await world.keys('Enter');
  await field.fill('Not this');
  await field.press('Escape');
  await expect(field).toBeHidden();
  expect((await api.row('Rooms', [M, 2])).values['Name']).toBe('Lantern Hall');
  // Esc closed the field, not Build mode
  expect(await world.building()).toBe(true);
});

test("the toast's Undo takes a dig back, and Ctrl+Shift+Z puts it back", async ({ page, api, app }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await oneRoom(world, maps);

  await world.go(DIR.W);
  await world.saved('Dug room');
  await app.changes.expectCount(2);
  await world.toast('Dug room').getByRole('button', { name: 'Undo' }).click();
  await expect.poll(() => api.rowIfAny('Rooms', [M, 2])).toBeNull();
  expect(await maps.exit(M, 1, DIR.W)).toBe(0);
  await app.changes.expectCount(1);
  // the room it was dug from is selected again
  await world.expectSelected(1);

  await app.redoKey();
  await expect.poll(async () => !!(await api.rowIfAny('Rooms', [M, 2]))).toBe(true);
  expect(await maps.exit(M, 1, DIR.W)).toBe(2);
  await app.changes.expectCount(2);
});

test('a key into a room drawn next door with no exit between joins them', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  // 1 → 2 east, 2 → 3 south, 1 → 4 south: 4 is drawn west of 3 with no way between them
  await maps.seed(M, [
    { room: 1, exits: { [DIR.E]: 2, [DIR.S]: 4 } },
    { room: 2, exits: { [DIR.W]: 1, [DIR.S]: 3 } },
    { room: 3, exits: { [DIR.N]: 2 } },
    { room: 4, exits: { [DIR.N]: 1 } },
  ]);
  await world.open(M, 4);
  const [p3, p4] = [await world.place(3), await world.place(4)];
  expect([p3!.x - p4!.x, p3!.y - p4!.y]).toEqual([1, 0]);
  await world.setBuilding(true);

  await world.go(DIR.E);
  await world.saved(/^Joined .* east to /);
  expect(await maps.exit(M, 4, DIR.E)).toBe(3);
  expect(await maps.exit(M, 3, DIR.W)).toBe(4);
  await world.expectSelected(3);
  // no room was made for it
  expect((await maps.map(M)).rooms).toHaveLength(4);

  // now there is an exit, the key walks it and makes nothing
  await world.go(DIR.W);
  await world.expectSelected(4);
  expect((await maps.map(M)).rooms).toHaveLength(4);
});

test('Shift and an arrow moves a room by hand: the side file keeps its place, never the game', async ({ page, api, app }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await maps.seed(M, [
    { room: 1, exits: { [DIR.E]: 2 } },
    { room: 2, exits: { [DIR.W]: 1 } },
  ]);
  await world.open(M, 2);
  await world.setBuilding(true);
  const at = (await world.place(2))!;
  await app.changes.expectCount(2);

  await world.keys('Shift+ArrowDown');
  await world.saved(/^Moved .*The map keeps this layout now/);
  const moved = (await world.place(2))!;
  expect([moved.x - at.x, moved.y - at.y]).toEqual([0, 1]);
  // the side file has both rooms' places: the first move pins every room where it is drawn
  await expect.poll(async () => (await maps.file()).maps[String(M)]?.pins?.['2']).toEqual([moved.x, moved.y]);
  expect(Object.keys((await maps.file()).maps[String(M)]!.pins).sort()).toEqual(['1', '2']);
  // the game is as it was: places are the editor's own
  await app.changes.expectCount(2);
  expect(await maps.exit(M, 1, DIR.E)).toBe(2);

  // a second move pins only that room's new cell
  await world.keys('Shift+ArrowRight');
  await world.saved(/^Moved /);
  await expect.poll(async () => (await maps.file()).maps[String(M)]?.pins?.['2']).toEqual([moved.x + 1, moved.y]);

  // Ctrl+Z twice: back where it was drawn, and the map laid out by its exits again
  await world.keys('ControlOrMeta+z');
  await expect.poll(async () => (await maps.file()).maps[String(M)]?.pins?.['2']).toEqual([moved.x, moved.y]);
  await world.keys('ControlOrMeta+z');
  await expect.poll(async () => Object.keys((await maps.file()).maps[String(M)]?.pins ?? {}).length).toBe(0);
  await expect.poll(() => world.place(2)).toEqual(expect.objectContaining({ x: at.x, y: at.y }));
});

test('a room in the way stops a move', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await maps.seed(M, [
    { room: 1, exits: { [DIR.E]: 2 } },
    { room: 2, exits: { [DIR.W]: 1 } },
  ]);
  await world.open(M, 2);
  await world.setBuilding(true);
  await world.keys('Shift+ArrowLeft');
  await expect(page.getByText(/is in the way\./).first()).toBeVisible();
  expect((await maps.file()).maps[String(M)]?.pins ?? {}).toEqual({});
});

test('clicking a room opens its card; the arrow keys walk its exits outside Build mode', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await world.open(1, 1);
  const r = (await maps.room(1, 1))!;
  const e = r.exits.find((x) => x.kind !== 8 && x.dir < 4)!;
  expect(e, 'room 1/1 has a plain exit').toBeTruthy();
  await world.go(e.dir);
  await world.expectSelected(e.to);
  await expect(world.inspector).toContainText(`Room 1/${e.to}`, { ignoreCase: true });
  // walking makes nothing
  expect(await api.changes()).toEqual([]);
  await world.click(1);
  await world.expectSelected(1);
  await expect(world.inspector).toContainText('Town Gates');
  await expect(world.inspector).toContainText('Room 1/1', { ignoreCase: true });
});

test('digging off a room of the stock world keeps the old exits as they were', async ({ page, api }) => {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await world.open(1, 1);
  await world.setBuilding(true);
  const before = (await api.row('Rooms', [1, 1])).values;
  // Town Gates has exits N S E W: the first free way among the corners digs
  const r = (await maps.room(1, 1))!;
  const dir = await world.freeWay(1, r.exits.map((e) => e.dir), [DIR.NE, DIR.NW, DIR.SE, DIR.SW]);
  test.skip(dir === null, 'no free corner beside Town Gates');
  await world.go(dir!);
  await world.saved('Dug room');
  const after = (await api.row('Rooms', [1, 1])).values;
  const n = Number(after[`Exit ${dir}`]);
  expect((await api.rowIfAny('Rooms', [1, n]))?.['Name'], 'the new room').toBeDefined();
  expect(before[`Exit ${dir}`]).toBe(0);
  for (const d of [0, 1, 2, 3]) {
    expect(after[`Exit ${d}`]).toBe(before[`Exit ${d}`]);
    expect(after[`Type ${d}`]).toBe(before[`Type ${d}`]);
    expect(after[`Para1 ${d}`]).toBe(before[`Para1 ${d}`]);
  }
  expect(await maps.exit(1, n, OPPOSITE[dir!]!)).toBe(1);
});
