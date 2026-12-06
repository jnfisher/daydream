// The Library's editors, one record type at a time: spells, classes, races, shops, where
// monsters spawn (a room's lair fields and a monster's spawns), a monster's attacks, abilities
// and who may use an item, text blocks (commands, chances, a script), actions (NMR's own tabs)
// and the spreadsheet grid with its column choices. Each edit is read back through the API, and
// most again after the server is stopped and started on the same files.
import { expect, test } from '../harness/fixtures';
import { Attacks, editText, GridView, Picker, section } from '../harness/editors';

test.describe('spells', () => {
  test('the spell and its power save, and survive reopening the game', async ({ page, app, api, world }) => {
    const card = await app.record('Spells', [1]);
    await expect(card.title).toHaveText('magic missile');
    const spell = section(card, 'The spell');
    await spell.set('Name', 'magic dart');
    await spell.set('Short Name', 'mdar');
    await spell.set('Req. Level', 2);
    await spell.set('Mana', 3);
    await spell.set('Magery', 2); // Priest
    const power = section(card, 'Its power');
    await power.set('Base Min', 5);
    await power.set('Base Max', 15);
    await power.set('LVLs/Max increase', 3);
    await card.save();

    const want = { Name: 'magic dart', 'Short Name': 'mdar', Level: 2, Mana: 3, 'Magery A': 2, Min: 5, Max: 15, 'LVLS Max Increase': 3 };
    expect((await api.row('Spells', [1])).values).toMatchObject(want);
    expect(await api.changes()).toEqual([expect.objectContaining({ table: 'spells', how: 'changed', what: 'spell 1' })]);
    // the tray reads the changes a moment after a save: let it, or that read can land while
    // the server is down and the tray keeps showing none
    await app.changes.expectCount(1);

    await world.restart();
    expect((await api.row('Spells', [1])).values).toMatchObject(want);
    // open the page afresh, as after reopening the game, so the tray's count is read anew
    await page.reload();
    await app.ready();
    const again = await app.record('Spells', [1]);
    await expect(again.title).toHaveText('magic dart');
    await expect(section(again, 'Its power').field('Base Max')).toHaveValue('15');
    await expect(section(again, 'The spell').field('Magery')).toHaveValue('2');
    await app.changes.expectCount(1);
  });

  test('its description and messages', async ({ app, api }) => {
    const card = await app.record('Spells', [1]);
    const see = section(card, 'What players see');
    await editText(see);
    await see.set('Desc 1', 'A dart of pure light');
    await see.set('Cast Msg A', 2);
    await card.save();
    const v = (await api.row('Spells', [1])).values;
    expect(v['Desc 1']).toBe('A dart of pure light');
    expect(v['Cast MSG A']).toBe(2);
    await expect(see.root.getByRole('button', { name: /^2 You cast %s!/ })).toBeVisible();
  });

  test('a number outside its range is caught before saving', async ({ app, api }) => {
    const card = await app.record('Spells', [1]);
    const spell = section(card, 'The spell');
    await spell.set('Mana', 'lots');
    await expect(spell.field('Mana')).toHaveAttribute('aria-invalid', 'true');
    await expect(card.saveButton).toBeDisabled();
    await spell.set('Mana', 4);
    await expect(spell.field('Mana')).toHaveAttribute('aria-invalid', 'false');
    await card.save();
    expect((await api.row('Spells', [1])).values['Mana']).toBe(4);
  });
});

test.describe('abilities', () => {
  test('a spell gains an ability picked by name, and loses one cleared', async ({ app, api, world }) => {
    const card = await app.record('Spells', [1]);
    const ab = section(card, 'Abilities');
    await expect(ab.field('0 Ability')).toHaveValue('17');
    await ab.add();
    await ab.pickFor('1 Ability', 'Accuracy', /^22/);
    await expect(ab.field('1 Ability')).toHaveValue('22');
    await expect(ab.root.getByText('Accuracy', { exact: true })).toBeVisible();
    await ab.set('1 Value', 5);
    await card.save();
    let v = (await api.row('Spells', [1])).values;
    expect([v['Ability 1'], v['Ability Value 1']]).toEqual([22, 5]);

    await ab.clear('0');
    await card.save();
    v = (await api.row('Spells', [1])).values;
    expect([v['Ability 0'], v['Ability Value 0'], v['Ability 1'], v['Ability Value 1']]).toEqual([0, 0, 22, 5]);

    await world.restart();
    v = (await api.row('Spells', [1])).values;
    expect([v['Ability 0'], v['Ability 1'], v['Ability Value 1']]).toEqual([0, 22, 5]);
    const again = await app.record('Spells', [1]);
    await expect(section(again, 'Abilities').field('1 Ability')).toHaveValue('22');
    await expect(section(again, 'Abilities').field('0 Ability')).toHaveCount(0);
  });

  test('an item gains an ability typed by number', async ({ app, api }) => {
    const card = await app.record('Items', [14]);
    const ab = section(card, 'Abilities');
    await ab.add();
    const slot = ab.root.locator('input[aria-label$=" Ability"]').last();
    const label = (await slot.getAttribute('aria-label'))!;
    const n = Number(label.split(' ')[0]);
    await slot.fill('2'); // AC
    await ab.set(`${n} Value`, 3);
    await expect(ab.root.getByText('AC', { exact: true })).toBeVisible();
    await card.save();
    const v = (await api.row('Items', [14])).values;
    expect([v[`Ability ${n}`], v[`Ability Value ${n}`]]).toEqual([2, 3]);
  });

  test('who may use an item: a class added by name, and taken off', async ({ app, api, world }) => {
    const card = await app.record('Items', [14]);
    const who = section(card, 'Who may use it');
    const classes = who.root.locator('.set', { hasText: 'Class' }).first();
    await classes.getByRole('button', { name: /^Add/ }).click();
    await new Picker(app.page).choose('Warrior', 'Warrior');
    await expect(classes.getByRole('button', { name: 'Take 1 off Class' })).toBeVisible();
    await card.save();
    expect((await api.row('Items', [14])).values['Class 0']).toBe(1);

    await world.restart();
    const again = await app.record('Items', [14]);
    const set = section(again, 'Who may use it').root.locator('.set', { hasText: 'Class' }).first();
    await set.getByRole('button', { name: 'Take 1 off Class' }).click();
    await again.save();
    expect((await api.row('Items', [14])).values['Class 0']).toBe(0);
  });
});

test.describe('classes and races', () => {
  test('a class: its numbers, its lists and an ability', async ({ app, api, world }) => {
    const card = await app.record('Classes', [1]);
    await expect(card.title).toHaveText('Warrior');
    const cls = section(card, 'The class');
    await cls.set('Exp %', 10);
    await cls.set('HP (min)', 7);
    await cls.set('HP (max)', 9);
    await cls.set('Magery', 1);
    await cls.set('Magery Level', 1);
    const ab = section(card, 'Abilities');
    await ab.add();
    await ab.pickFor('1 Ability', 'Stealth', /^27/);
    await ab.set('1 Value', 1);
    await card.save();

    const want = { 'EXP %': 10, 'Min HP': 7, 'Max HP': 9, 'Magic Type': 1, 'Magic LVL': 1, 'Ability 1': 27, 'Ability Value 1': 1 };
    expect((await api.row('Classes', [1])).values).toMatchObject(want);
    await world.restart();
    expect((await api.row('Classes', [1])).values).toMatchObject(want);
    const again = await app.record('Classes', [1]);
    await expect(section(again, 'The class').field('HP (max)')).toHaveValue('9');
  });

  test('a race: its stat ranges in the table, and its points', async ({ app, api, world }) => {
    const card = await app.record('Races', [1]);
    await expect(card.title).toHaveText('Human');
    const race = section(card, 'The race');
    await race.set('Strength Min STR', 45);
    await race.set('Strength Max STR', 110);
    await race.set('Charm Max CHM', 90);
    await race.set('Starting Cp', 120);
    await race.set('Hp Bonus', 2);
    await card.save();
    const want = { 'Min STR': 45, 'Max STR': 110, 'Max CHM': 90, CP: 120, 'HP Bonus': 2 };
    expect((await api.row('Races', [1])).values).toMatchObject(want);
    // the struck-through old value shows what it was
    await expect(race.root.locator('.matrix-t s.was').first()).toHaveText('40');

    await world.restart();
    expect((await api.row('Races', [1])).values).toMatchObject(want);
    const again = await app.record('Races', [1]);
    await expect(section(again, 'The race').field('Strength Max STR')).toHaveValue('110');
  });

  test('a new race, copied from Human', async ({ app, api }) => {
    const card = await app.record('Races', [1]);
    const rows = await api.rows('Races');
    const next = Math.max(...rows.map(([k]) => Number(k[0]))) + 1;
    const copy = await card.copy([next]);
    await expect(app.page).toHaveURL(new RegExp(`#/races/${next}$`));
    await section(copy, 'The race').set('Name', 'Highlander');
    await copy.save();
    const v = (await api.row('Races', [next])).values;
    expect(v['Name']).toBe('Highlander');
    expect(v['Min STR']).toBe(40);
  });
});

test.describe('shops', () => {
  test('what a shop sells: a line changed, one cleared, one added', async ({ app, api, world }) => {
    const card = await app.record('Shops', [3]);
    await expect(card.title).toHaveText('General Store');
    const shop = section(card, 'The shop');
    await shop.set('Markup %', 120);
    await shop.set('Max LVL', 8);
    const stock = section(card, 'What it sells');
    await stock.set('1 Max', 45);
    await stock.clear('7');
    await expect(stock.field('7 Item')).toHaveCount(0);
    await stock.add();
    await stock.pickFor('7 Item', 'hauberk', 'chainmail hauberk');
    await expect(stock.field('7 Item')).toHaveValue('14');
    await stock.set('7 Max', 3);
    await stock.set('7 Normal', 2);
    await card.save();

    const want = { MarkUp: 120, 'Max Lvl': 8, 'Max 1': 45, 'Item 7': 14, 'Max 7': 3, 'Normal 7': 2 };
    expect((await api.row('Shops', [3])).values).toMatchObject(want);
    await world.restart();
    expect((await api.row('Shops', [3])).values).toMatchObject(want);
    const again = await app.record('Shops', [3]);
    const s = section(again, 'What it sells');
    await expect(s.field('7 Item')).toHaveValue('14');
    await expect(s.root.getByRole('button', { name: /^14 chainmail hauberk/ })).toBeVisible();
  });

  test('a shop for one class only', async ({ app, api }) => {
    const card = await app.record('Shops', [3]);
    const shop = section(card, 'The shop');
    await shop.pickFor('Class', 'Warrior', 'Warrior');
    await expect(shop.field('Class')).toHaveValue('1');
    await card.save();
    expect((await api.row('Shops', [3])).values['Class Limit']).toBe(1);
  });
});

test.describe('where monsters spawn', () => {
  test("a room made a lair for a monster's index shows on the monster", async ({ app, api, world }) => {
    // the mad wizard (group 6, index 100) is out of every group 6 room's reach
    let mon = await app.record('Monsters', [129]);
    await expect(mon.title).toHaveText('mad wizard');
    const spawns = section(mon, 'Where it spawns');
    await expect(spawns.root).toContainText(/No room spawns it: the rooms of .* take index 0 to 66, and its index is 100\./);

    const room = await app.record('Rooms', [1, 1]);
    const here = section(room, 'Monsters here');
    await here.set('Monster Type', 6);
    await here.set('Min Index', 100);
    await here.set('Max Index', 100);
    await here.set('Max Regen', 2);
    await room.save();
    expect((await api.row('Rooms', [1, 1])).values).toMatchObject({ 'Mon Type': 6, 'Min Index': 100, 'Max Index': 100, 'Max Regen': 2 });
    const ladder = await api.get(`/api/spawns?group=6`);
    expect(ladder.ranges).toContainEqual(expect.objectContaining({ min: 100, max: 100, rooms: 1, maps: [[1, 1]] }));

    mon = await app.record('Monsters', [129]);
    await expect(section(mon, 'Where it spawns').root).toContainText('1 room spawns it, on map 1.');

    await world.restart();
    mon = await app.record('Monsters', [129]);
    await expect(section(mon, 'Where it spawns').root).toContainText('1 room spawns it, on map 1.');
  });

  test("moving a monster's index moves where it spawns", async ({ app, api }) => {
    const mon = await app.record('Monsters', [129]);
    const who = section(mon, 'Who it is');
    await who.set('Index', 30);
    await mon.save();
    expect((await api.row('Monsters', [129])).values['Index']).toBe(30);
    await expect(section(mon, 'Where it spawns').root).toContainText(/rooms? spawns? it/);
    await expect(section(mon, 'Where it spawns').root).not.toContainText('No room spawns it');
  });
});

test.describe("a monster's attacks", () => {
  test('changing, adding and clearing attacks', async ({ app, api, world }) => {
    const card = await app.record('Monsters', [1]);
    const atk = new Attacks(card);
    await expect(atk.attack(1)).toBeVisible();
    await expect(atk.legend.first()).toContainText('Attack 1 100%');

    await atk.set(1, 'Attack%', 70);
    // a new attack goes in the first slot that holds nothing (the rat's 2 to 4 hold old numbers),
    // and only that slot opens
    await atk.add();
    await expect(atk.root.locator('section.atk')).toHaveCount(2);
    const n = 5;
    await expect(atk.field(n, 'Type')).toHaveValue('1');
    await atk.set(n, 'Attack%', 100); // the chances add up as they go: this one takes 70 to 99
    await atk.set(n, 'Accu/Spell', 15);
    await atk.set(n, 'MinH/Cast%', 3);
    await atk.set(n, 'MaxH/CastLvL', 8);
    await atk.set(n, 'Energy', 500);
    await atk.set(n, 'Hit Msg', 27);
    await expect(atk.legend).toHaveText(['Attack 1 70%', `Attack ${n} 30%`]);
    await expect(atk.attack(n)).toContainText('30% of blows');
    await card.save();

    const s = n - 1;
    const want = {
      'Attack % 0': 70,
      [`Attack Type ${s}`]: 1,
      [`Attack % ${s}`]: 100,
      [`Attack Accu/Spell ${s}`]: 15,
      [`Attack Min Hit/Cast % ${s}`]: 3,
      [`Attack Max Hit/Cast LVL ${s}`]: 8,
      [`Attack Energy ${s}`]: 500,
      [`Attack Hit Msg ${s}`]: 27,
    };
    expect((await api.row('Monsters', [1])).values).toMatchObject(want);

    await world.restart();
    expect((await api.row('Monsters', [1])).values).toMatchObject(want);
    const again = new Attacks(await app.record('Monsters', [1]));
    await expect(again.attack(n)).toBeVisible();
    await again.clear(n);
    await expect(again.attack(n)).toHaveCount(0);
    await app.card().save();
    const v = (await api.row('Monsters', [1])).values;
    expect([v[`Attack Type ${s}`], v[`Attack % ${s}`], v[`Attack Energy ${s}`]]).toEqual([0, 0, 0]);
  });

  test('a spell attack names its spell', async ({ app, api }) => {
    const card = await app.record('Monsters', [1]);
    const atk = new Attacks(card);
    await atk.set(1, 'Type', 2); // spell
    await atk.set(1, 'Accu/Spell', 1);
    await expect(atk.attack(1)).toContainText(/Casts magic missile at level/);
    await card.save();
    const v = (await api.row('Monsters', [1])).values;
    expect([v['Attack Type 0'], v['Attack Accu/Spell 0']]).toEqual([2, 1]);
  });

  test('its spells between rounds and its drops', async ({ app, api, world }) => {
    const card = await app.record('Monsters', [1]);
    const spells = section(card, 'Spells between rounds');
    await spells.add();
    await spells.pickFor('0 Spell', 'magic missile', 'magic missile');
    await spells.set('0 %', 25);
    await spells.set('0 LvL', 3);
    const drops = section(card, 'What it drops');
    await drops.set('Gold', 4);
    await drops.add();
    await drops.set('0 Item', 14);
    await drops.set('0 %', 5);
    await card.save();
    const want = { 'Spell Number 0': 1, 'Spell Cast % 0': 25, 'Spell Cast LVL 0': 3, Gold: 4, 'Item Number 0': 14, 'Item Drop % 0': 5 };
    expect((await api.row('Monsters', [1])).values).toMatchObject(want);
    await world.restart();
    expect((await api.row('Monsters', [1])).values).toMatchObject(want);
  });
});

test.describe('text blocks', () => {
  test("a room's commands: a new command shows as it is typed, and saves", async ({ app, api, world }) => {
    const card = await app.record('Textblocks', [997, 0]);
    const text = section(card, 'The text');
    const does = section(card, 'What it does');
    await expect(does.root).toContainText('What players can type in a room that uses it');
    await expect(does.root.locator('code.pat', { hasText: 'roll dice' })).toBeVisible();

    await editText(text);
    const before = String((await api.row('Textblocks', [997, 0])).values['Data']);
    const after = `${before}spin wheel:price 500 1560:random 1020\n`;
    await text.set('Data', after);
    await expect(does.root.locator('code.pat', { hasText: 'spin wheel' })).toBeVisible();
    await card.save();
    expect((await api.row('Textblocks', [997, 0])).values['Data']).toBe(after);

    await world.restart();
    expect((await api.row('Textblocks', [997, 0])).values['Data']).toBe(after);
    const again = await app.record('Textblocks', [997, 0]);
    await expect(section(again, 'What it does').root.locator('code.pat', { hasText: 'spin wheel' })).toBeVisible();
  });

  test('a random block: its chances follow the numbers', async ({ app, api }) => {
    const card = await app.record('Textblocks', [871, 0]);
    const does = section(card, 'What it does');
    await expect(does.root).toContainText('One roll of 0 to 99 runs one line');
    const chances = does.root.locator('.chance .pct');
    await expect(chances.first()).toHaveText('8%');

    const text = section(card, 'The text');
    await editText(text);
    await text.set('Data', '50:message 1423\n100:message 1424\n');
    await expect(chances).toHaveText(['50%', '50%']);
    await card.save();
    expect((await api.row('Textblocks', [871, 0])).values['Data']).toBe('50:message 1423\n100:message 1424\n');
  });

  test('a script: its steps, and Link To', async ({ app, api, world }) => {
    const card = await app.record('Textblocks', [2, 0]);
    const text = section(card, 'The text');
    await editText(text);
    await text.set('Data', 'minlevel 5 1560:giveitem 14:text 3');
    await text.set('Link To', 4);
    const does = section(card, 'What it does');
    await expect(does.root).toContainText('Run as a whole');
    await expect(does.root.getByRole('button', { name: /^14 chainmail hauberk/ })).toBeVisible();
    await card.save();
    const want = { Data: 'minlevel 5 1560:giveitem 14:text 3', 'Link To': 4 };
    expect((await api.row('Textblocks', [2, 0])).values).toMatchObject(want);
    await world.restart();
    expect((await api.row('Textblocks', [2, 0])).values).toMatchObject(want);
  });

  test('a new part of a block', async ({ app, api }) => {
    const list = await app.table('Textblocks');
    const card = await list.create([997, 1]);
    await expect(app.page).toHaveURL(/#\/textblocks\/997\/1$/);
    const text = section(card, 'The text');
    await editText(text);
    await text.set('Data', 'dance:text 3');
    await card.save();
    expect((await api.row('Textblocks', [997, 1])).values['Data']).toBe('dance:text 3');
  });

  test("going from one block to another never shows the first one's uses", async ({ app }) => {
    const card = await app.record('Textblocks', [997, 0]);
    const where = section(card, 'Where it is used');
    await expect(where.root.getByRole('button', { name: /Lucky Strike Casino/ }).first()).toBeVisible();
    await app.page.evaluate(() => (location.hash = '#/textblocks/871/0'));
    await expect(card.root).toHaveAttribute('aria-label', /871/);
    // until block 871's uses are read, the section must not list block 997's
    await expect(where.root.getByRole('button', { name: /Lucky Strike Casino/ })).toHaveCount(0, { timeout: 200 });
    await expect(where.root.getByRole('button', { name: /^868\/0/ })).toBeVisible();
  });
});

test.describe('actions', () => {
  test("an action's lines, on NMR's own tabs", async ({ app, api, world }) => {
    const card = await app.record('Actions', ['bow']);
    await card.set('Single to User', 'You bow low.');
    await card.set('Single to Room', '%s bows low.');
    await card.save();
    const want = { 'Single to User': 'You bow low.', 'Single to Room': '%s bows low.' };
    expect((await api.row('Actions', ['bow'])).values).toMatchObject(want);
    await world.restart();
    expect((await api.row('Actions', ['bow'])).values).toMatchObject(want);
    const again = await app.record('Actions', ['bow']);
    await expect(again.field('Single to User')).toHaveValue('You bow low.');
  });
});

test.describe('the grid', () => {
  test('columns picked, sorted, remembered, and the usual ones back', async ({ app, page }) => {
    const grid = await GridView.open(page, 'Spells');
    const usual = await grid.headerTexts();
    expect(usual[0]).toBe('Name');
    expect(usual).not.toContain('Difficulty');
    await expect(grid.says).toContainText(`${usual.length} columns · in number order`);

    await grid.toggleColumn('Difficulty');
    await expect(grid.columnBox('Difficulty')).toBeChecked();
    await grid.closeColumns();
    await expect(grid.headers.filter({ hasText: 'Difficulty' })).toHaveCount(1);
    await expect.poll(() => grid.cell('1', 'Difficulty')).toBe('15');
    await expect(grid.says).toContainText(`${usual.length + 1} columns`);

    // sort: lowest first, then highest first, then back to number order
    await grid.sortBy('Difficulty');
    await expect(grid.says).toContainText('by Difficulty, lowest first');
    await grid.sortBy('Difficulty');
    await expect(grid.says).toContainText('by Difficulty, highest first');
    const cells = await grid.rows.locator(`td:nth-child(${(await grid.headerTexts()).indexOf('Difficulty') + 2})`).allInnerTexts();
    const nums = cells.slice(0, 10).map((c) => Number(c.replace(/,/g, '')));
    expect(nums).toEqual([...nums].sort((a, b) => b - a));
    await grid.sortBy('Difficulty');
    await expect(grid.says).toContainText('in number order');

    // the choice is remembered in this browser
    await page.reload();
    await expect(grid.rows.first()).toBeVisible({ timeout: 30_000 });
    expect(await grid.headerTexts()).toContain('Difficulty');

    // take one off, then the usual ones back
    await grid.toggleColumn('Difficulty');
    await grid.closeColumns();
    await expect(grid.headers.filter({ hasText: 'Difficulty' })).toHaveCount(0);
    await grid.toggleColumn('Mana');
    await grid.toggleColumn('Energy');
    await grid.columns.getByRole('button', { name: 'The usual ones' }).click();
    await grid.closeColumns();
    expect(await grid.headerTexts()).toEqual(usual);
  });

  test('finding a column by name in the picker', async ({ page }) => {
    const grid = await GridView.open(page, 'Shops');
    await grid.openColumns();
    await grid.columns.getByRole('searchbox', { name: 'Find a column' }).fill('markup');
    await expect(grid.columns.getByRole('checkbox')).toHaveCount(1);
    await grid.columnBox('Markup %').check();
    await grid.closeColumns();
    expect(await grid.headerTexts()).toContain('Markup %');
    await expect.poll(() => grid.cell('3', 'Markup %')).toBe('100');
  });

  test('the search and chips narrow the grid, and a row opens its card', async ({ app, page }) => {
    const grid = await GridView.open(page, 'Spells');
    await app.list().find('magic missile');
    await expect(grid.rows).toHaveCount(1);
    await grid.rows.first().locator('td').nth(2).click();
    await expect(page).toHaveURL(/#\/spells\/1$/);
    await expect(app.card().title).toHaveText('magic missile');
  });

  test('an edit shows in the grid, and is marked changed', async ({ app, api, page }) => {
    const grid = await GridView.open(page, 'Spells');
    await expect.poll(() => grid.cell('1', 'Mana')).toBe('1');
    await api.save('Spells', [1], { Mana: 7 });
    // the grid reads again after a write made in the page; one through the API needs a reload
    await page.reload();
    await expect(grid.rows.first()).toBeVisible({ timeout: 30_000 });
    await expect.poll(() => grid.cell('1', 'Mana')).toBe('7');
    await expect(grid.row('1').locator('.cdot')).toBeVisible();

    // an edit in the page: open the card, save, back to the grid
    const card = await app.record('Spells', [1]);
    await section(card, 'The spell').set('Mana', 9);
    await card.save();
    await page.goBack();
    await expect(grid.rows.first()).toBeVisible({ timeout: 30_000 });
    await expect.poll(() => grid.cell('1', 'Mana')).toBe('9');
  });

  test('a list column reads as words, and CSV writes what is shown', async ({ app, page }) => {
    const grid = await GridView.open(page, 'Shops');
    const headers = await grid.headerTexts();
    expect(headers).toContain('Type');
    await expect.poll(() => grid.cell('3', 'Type')).not.toMatch(/^\d+$/);
    await app.list().find('General Store');
    const download = page.waitForEvent('download');
    await grid.root.getByRole('button', { name: 'CSV' }).click();
    const file = await download;
    expect(file.suggestedFilename()).toBe('shops.csv');
    const csv = await (await file.createReadStream()).toArray().then((b) => Buffer.concat(b).toString('utf8'));
    const lines = csv.trim().split(/\r?\n/);
    expect(lines[0]).toMatch(/^Number,Name/);
    expect(lines.some((l) => l.startsWith('3,General Store'))).toBe(true);
    await expect(app.toast(/^Wrote \d+ shops? to shops\.csv/)).toBeVisible();
  });
});
