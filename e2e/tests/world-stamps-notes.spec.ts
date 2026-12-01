// The World map's stamps (S) and the builder's notes (N, Shift+N, the Notes menu). The stamps are
// put down on map 30, which the stock world does not use, so the cells around its seeded rooms
// are free. Every stamp is checked through the Rooms records; notes are checked in the map's side
// file, and never touch the game.
import { expect, test } from '../harness/fixtures';
import { DIR, MapApi, WorldMap } from '../harness/map';
import { NoteEditor, NotesMenu, notesOf, savedStamps, StampDrawer } from '../harness/map-stamps';

test.use({ reducedMotion: 'reduce', viewport: { width: 1600, height: 1000 } });

const M = 30;

/** Map 30 with one room (Seed Room, 30/1), open on it. */
async function seeded(page: import('@playwright/test').Page, api: import('../harness/api').Api) {
  const world = new WorldMap(page);
  const maps = new MapApi(api);
  await maps.seed(M, [{ room: 1, name: 'Seed Room' }]);
  await world.open(M, 1);
  return { world, maps, at: (await world.place(1))! };
}

const roomsOf = async (maps: MapApi) =>
  (await maps.map(M)).rooms.map((r) => r.room).sort((a, b) => a - b);

test.describe('stamps', () => {
  test('a corridor put down makes its rooms in a row, and one undo takes it all back', async ({ page, api, app }) => {
    const { world, maps, at } = await seeded(page, api);
    const drawer = new StampDrawer(page, world);
    await drawer.open();
    await drawer.pick('Corridor');
    // two cells east of the seed room, so it touches nothing
    await drawer.putAt(at.x + 2, at.y);
    await world.saved(/^Stamped a corridor: 5 rooms 30\/2–6/);
    expect(await roomsOf(maps)).toEqual([1, 2, 3, 4, 5, 6]);
    // a chain west to east, each way
    for (let n = 2; n < 6; n++) {
      expect(await maps.exit(M, n, DIR.E)).toBe(n + 1);
      expect(await maps.exit(M, n + 1, DIR.W)).toBe(n);
    }
    // nothing joins the seed room, and the new rooms copy its name (the brush)
    expect(await maps.exit(M, 1, DIR.E)).toBe(0);
    expect((await api.row('Rooms', [M, 4])).values['Name']).toBe('Seed Room');
    // drawn where it was put down: the first stamp pins every room of the map
    for (let n = 2; n <= 6; n++) expect(await world.place(n)).toEqual(expect.objectContaining({ x: at.x + n, y: at.y }));
    const pins = (await maps.file()).maps[String(M)]?.pins ?? {};
    expect(pins['2']).toEqual([at.x + 2, at.y]);
    expect(pins['1']).toEqual([at.x, at.y]);
    await app.changes.expectCount(6);

    await app.undoKey();
    await expect.poll(() => roomsOf(maps)).toEqual([1]);
    await expect.poll(async () => Object.keys((await maps.file()).maps[String(M)]?.pins ?? {}).length).toBe(0);
    await app.changes.expectCount(1);

    await app.redoKey();
    await expect.poll(() => roomsOf(maps)).toEqual([1, 2, 3, 4, 5, 6]);
    await expect.poll(async () => (await maps.file()).maps[String(M)]?.pins?.['6']).toEqual([at.x + 6, at.y]);
  });

  test('R turns the stamp a quarter: the corridor runs south', async ({ page, api }) => {
    const { world, maps, at } = await seeded(page, api);
    const drawer = new StampDrawer(page, world);
    await drawer.open();
    await drawer.pick('Corridor');
    // [ makes it shorter: 4 rooms
    await world.keys('BracketLeft');
    await expect(drawer.root.locator('.size .n')).toHaveText('4');
    await world.keys('r');
    await drawer.putAt(at.x, at.y + 2);
    await world.saved(/^Stamped a corridor: 4 rooms 30\/2–5/);
    for (let n = 2; n < 5; n++) {
      expect(await maps.exit(M, n, DIR.S)).toBe(n + 1);
      expect(await maps.exit(M, n + 1, DIR.N)).toBe(n);
    }
    expect(await world.place(5)).toEqual(expect.objectContaining({ x: at.x, y: at.y + 5 }));
  });

  test('Q and E turn the stamp both ways, the map hint shows them, and the drawer has a button for each', async ({ page, api }) => {
    const { world, maps, at } = await seeded(page, api);
    const drawer = new StampDrawer(page, world);
    await drawer.open();
    await drawer.pick('Corridor');
    const hint = page.locator('.map-hint');
    await expect(hint).toContainText('Stamp');
    await expect(hint.locator('.kbd', { hasText: /^Q$/ })).toBeVisible();
    await expect(hint.locator('.kbd', { hasText: /^E$/ })).toBeVisible();
    await expect(drawer.root.getByRole('button', { name: 'Turn left' })).toBeVisible();
    await expect(drawer.root.getByRole('button', { name: 'Turn right' })).toBeVisible();
    // Q: a quarter counter-clockwise, so the corridor runs north
    await world.keys('BracketLeft');
    await world.keys('q');
    await drawer.putAt(at.x, at.y - 2);
    await world.saved(/^Stamped a corridor: 4 rooms 30\/2–5/);
    for (let n = 2; n < 5; n++) {
      expect(await maps.exit(M, n, DIR.N)).toBe(n + 1);
      expect(await maps.exit(M, n + 1, DIR.S)).toBe(n);
    }
    expect(await world.place(5)).toEqual(expect.objectContaining({ x: at.x, y: at.y - 5 }));
    // put away and picked up again, it is upright; E twice, then the Turn left button: one
    // quarter clockwise in all, so the next runs south
    await drawer.shape('Corridor').click();
    await expect(drawer.shape('Corridor')).toHaveAttribute('aria-selected', 'false');
    await drawer.pick('Corridor');
    await world.keys('e');
    await world.keys('e');
    await drawer.root.getByRole('button', { name: 'Turn left' }).click();
    await drawer.putAt(at.x + 3, at.y + 2);
    await world.saved(/^Stamped a corridor: 5 rooms 30\/6–10/);
    for (let n = 6; n < 10; n++) {
      expect(await maps.exit(M, n, DIR.S)).toBe(n + 1);
      expect(await maps.exit(M, n + 1, DIR.N)).toBe(n);
    }
    expect(await world.place(10)).toEqual(expect.objectContaining({ x: at.x + 3, y: at.y + 6 }));
  });

  test('a stamp over a room joins it rather than making one there', async ({ page, api }) => {
    const { world, maps, at } = await seeded(page, api);
    const drawer = new StampDrawer(page, world);
    await drawer.open();
    await drawer.pick('Corridor');
    // its first cell on the seed room
    await drawer.putAt(at.x, at.y);
    await world.saved(/^Stamped a corridor: 4 rooms 30\/2–5 · .*joined 1/);
    expect(await roomsOf(maps)).toEqual([1, 2, 3, 4, 5]);
    expect(await maps.exit(M, 1, DIR.E)).toBe(2);
    expect(await maps.exit(M, 2, DIR.W)).toBe(1);
    // the room it joined keeps its name
    expect((await api.row('Rooms', [M, 1])).values['Name']).toBe('Seed Room');
  });

  test('"Join the rooms it touches" (J) links a stamp put down beside a room', async ({ page, api }) => {
    const { world, maps, at } = await seeded(page, api);
    const drawer = new StampDrawer(page, world);
    await drawer.open();
    await drawer.pick('Corridor');
    await drawer.putAt(at.x + 1, at.y);
    await world.saved(/^Stamped a corridor/);
    // without J: beside it, not joined
    expect(await maps.exit(M, 1, DIR.E)).toBe(0);
    await app_undo(page);
    await expect.poll(() => roomsOf(maps)).toEqual([1]);

    await drawer.pick('Corridor');
    await world.keys('j');
    await expect(drawer.root.getByRole('switch').first()).toBeChecked();
    await drawer.putAt(at.x + 1, at.y);
    await world.saved(/^Stamped a corridor/);
    const first = await maps.exit(M, 1, DIR.E);
    expect(first).toBeGreaterThan(1);
    expect(await maps.exit(M, first, DIR.W)).toBe(1);
  });

  test('rooms picked with Select saved as a stamp, then put down from the drawer', async ({ page, api, app }) => {
    const world = new WorldMap(page);
    const maps = new MapApi(api);
    // an L of three rooms: 1 east 2, 2 south 3
    await maps.seed(M, [
      { room: 1, name: 'Bend', exits: { [DIR.E]: 2 } },
      { room: 2, name: 'Bend', exits: { [DIR.W]: 1, [DIR.S]: 3 } },
      { room: 3, name: 'Bend', exits: { [DIR.N]: 2 } },
    ]);
    await world.open(M, 1);
    const at = (await world.place(1))!;
    await world.keys('v');
    // the Select tool's code loads the first time: Ctrl+A picks every room once its panel is up
    await expect(page.locator('section.drawer[aria-label="Select rooms"]')).toBeVisible({ timeout: 15_000 });
    const save = page.getByRole('button', { name: /Stamp.*Save as a stamp/ });
    await expect(async () => {
      await world.keys('ControlOrMeta+a');
      await expect(save).toBeVisible({ timeout: 2_000 });
    }).toPass({ timeout: 15_000 });
    await save.click();
    const name = page.getByRole('textbox', { name: "The stamp's name" });
    await name.fill('Little bend');
    await page.getByRole('button', { name: 'Save stamp' }).click();
    await expect(page.getByText('Saved as “Little bend”')).toBeVisible();
    // kept beside the working copy, not in the game
    const kept = await savedStamps(api);
    expect(kept.map((s) => s.name)).toEqual(['Little bend']);
    expect(kept[0]!.cells).toHaveLength(3);
    expect(kept[0]!.links).toHaveLength(2);
    await app.changes.expectCount(3);

    await page.getByRole('button', { name: 'Put it down' }).click();
    const drawer = new StampDrawer(page, world);
    await expect(drawer.root).toBeVisible();
    await expect(drawer.shape('Little bend')).toHaveAttribute('aria-selected', 'true');
    await drawer.putAt(at.x + 4, at.y);
    await world.saved(/^Stamped “Little bend”: 3 rooms 30\/4–6/);
    expect(await roomsOf(maps)).toEqual([1, 2, 3, 4, 5, 6]);
    // the same shape: one room east of the first, and one south of that
    const [a, b, c] = [await world.place(4), await world.place(5), await world.place(6)];
    const cells = [a, b, c].map((p) => [p!.x - at.x - 4, p!.y - at.y]);
    expect(cells).toEqual(expect.arrayContaining([[0, 0], [1, 0], [1, 1]]));
    // the new rooms copy the room it was saved with
    expect((await api.row('Rooms', [M, 5])).values['Name']).toBe('Bend');
  });

  test('the drawer lists the stamps saved; Delete takes one away and Ctrl+Z brings it back', async ({ page, api }) => {
    await api.post('/api/map/stamps', { name: 'Pair', cells: [[0, 0], [1, 0]], links: [{ a: 0, dir: DIR.E, b: 1 }] });
    const { world } = await seeded(page, api);
    const drawer = new StampDrawer(page, world);
    await drawer.open();
    await drawer.pick('Pair');
    await drawer.root.getByRole('button', { name: 'Delete' }).click();
    await expect(drawer.shape('Pair')).toHaveCount(0);
    await expect.poll(async () => (await savedStamps(api)).length).toBe(0);
    await page.keyboard.press('ControlOrMeta+z');
    await expect.poll(async () => (await savedStamps(api)).map((s) => s.name)).toEqual(['Pair']);
    await expect(drawer.shape('Pair')).toBeVisible();
  });
});

/** Ctrl+Z with the focus out of any field. */
async function app_undo(page: import('@playwright/test').Page) {
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('ControlOrMeta+z');
}

test.describe('notes', () => {
  test('N writes a note on the selected room, kept in the side file and never in the game', async ({ page, api, app }) => {
    const { world } = await seeded(page, api);
    const changes = (await api.changes()).length;
    await world.keys('n');
    const ed = new NoteEditor(page);
    await expect(ed.root).toBeVisible();
    await expect(ed.root).toHaveAttribute('aria-label', /^New note on /);
    await ed.text.fill('Needs a lever here');
    await ed.keep();
    await expect.poll(() => notesOf(api, M)).toEqual([expect.objectContaining({ kind: 'note', text: 'Needs a lever here', rooms: [1] })]);
    expect((await api.changes()).length).toBe(changes);
    await app.changes.expectCount(changes);

    // N again opens the same note to change it
    await world.keys('n');
    await expect(ed.root).toHaveAttribute('aria-label', /^Change the note on /);
    await expect(ed.text).toHaveValue('Needs a lever here');
    await ed.text.fill('Needs two levers');
    await ed.keep();
    await expect.poll(async () => (await notesOf(api, M)).map((n) => n.text)).toEqual(['Needs two levers']);

    // and Delete takes it away
    await world.keys('n');
    await ed.remove();
    await expect.poll(() => notesOf(api, M)).toEqual([]);
  });

  test('Esc puts a new note away unwritten', async ({ page, api }) => {
    const { world } = await seeded(page, api);
    await world.keys('n');
    const ed = new NoteEditor(page);
    await ed.text.fill('Never mind');
    await ed.text.press('Escape');
    await expect(ed.root).toBeHidden();
    expect(await notesOf(api, M)).toEqual([]);
  });

  test('Shift+N labels the selected room', async ({ page, api }) => {
    const { world } = await seeded(page, api);
    await world.keys('Shift+N');
    const ed = new NoteEditor(page);
    await expect(ed.root).toHaveAttribute('aria-label', /^New label on /);
    await ed.text.fill('North gate');
    await ed.root.getByRole('radio', { name: /mint/i }).click();
    await ed.text.press('Enter');
    await expect(ed.root).toBeHidden();
    await expect.poll(() => notesOf(api, M)).toEqual([expect.objectContaining({ kind: 'label', text: 'North gate', rooms: [1], colour: 'mint' })]);
  });

  test('a to-do is ticked done from the Notes menu, and Ctrl+Z unticks it', async ({ page, api }) => {
    const { world } = await seeded(page, api);
    await world.keys('n');
    const ed = new NoteEditor(page);
    await ed.text.fill('Add a shop');
    await ed.checkbox('A thing to do').check();
    await ed.keep();
    await expect.poll(() => notesOf(api, M)).toEqual([expect.objectContaining({ text: 'Add a shop', todo: true })]);

    const menu = new NotesMenu(page);
    await expect(menu.button).toHaveAccessibleName('Notes on the map: 1 to do');
    await menu.open();
    await expect(menu.rows).toHaveCount(1);
    await menu.done('Add a shop').check();
    await expect.poll(async () => (await notesOf(api, M))[0]?.done).toBe(true);
    await expect(menu.button).toHaveAccessibleName('Notes on the map');
    // To do now lists nothing; All still has it, done
    await menu.show('To do');
    await expect(menu.pop.getByText(`Nothing left to do on map ${M}.`)).toBeVisible();
    await menu.show('All');
    await expect(menu.rows.filter({ hasText: 'Add a shop' })).toHaveClass(/done/);
    await page.keyboard.press('Escape');
    await expect(menu.pop).toBeHidden();

    await app_undo(page);
    await expect.poll(async () => (await notesOf(api, M))[0]?.done ?? false).toBe(false);
  });

  test("the Notes menu's own buttons write a note and a label on the room selected", async ({ page, api }) => {
    const { world } = await seeded(page, api);
    const menu = new NotesMenu(page);
    await menu.open();
    await menu.pop.getByRole('button', { name: /^A note on / }).click();
    const ed = new NoteEditor(page);
    await ed.text.fill('From the menu');
    await ed.keep();
    await menu.open();
    await menu.pop.getByRole('button', { name: /^A label by it/ }).click();
    await ed.text.fill('Menu label');
    await ed.keep();
    await expect.poll(async () => (await notesOf(api, M)).map((n) => `${n.kind}:${n.text}`).sort()).toEqual(['label:Menu label', 'note:From the menu']);
    // the menu lists both, and a row opens its note
    await menu.open();
    await menu.show('All');
    await expect(menu.rows).toHaveCount(2);
    await menu.rows.filter({ hasText: 'From the menu' }).getByRole('button').click();
    await expect(ed.root).toHaveAttribute('aria-label', /^Change the note on /);
    void world;
  });
});
