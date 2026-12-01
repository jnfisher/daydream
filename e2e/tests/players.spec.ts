// The Players place: the overview, users (editing, the list's chips, problems, delete), NMR's
// user tools (Revive, Copy User, Export/Import, Paste stats/inventory/spellbook), gangs and bank
// books. The stock world has no players, so each test seeds invented ones (harness/players.ts)
// and reads back through the API what the UI wrote.
import { expect, test, recordHash } from '../harness/fixtures';
import { BOB, Players, fixProblem, seedPlayers } from '../harness/players';

test.describe('the overview', () => {
  test('a world nobody plays says so', async ({ app, page }) => {
    await new Players(app).open();
    await expect(page.getByText('Nobody plays this world yet.')).toBeVisible();
    await expect(app.list().count).toHaveText('0 users');
  });

  test('counts, ranks and lists who plays', async ({ app, api, page }) => {
    await seedPlayers(api);
    const players = new Players(app);
    const roster = await players.open();
    await expect(roster.says).toHaveText('3 users, level 16 on average, in 1 gang, with 2 bank books holding 12,445 copper.');
    expect(await roster.ranks()).toEqual(['Annabel', 'Bobo', 'Cidric']);
    await expect(roster.section('Classes played')).toContainText('Warrior');
    await expect(roster.section('Classes played')).toContainText('Dwarf');
    // the gang counts the users who name it, not its own Members
    const gangs = roster.section('Gangs');
    await expect(gangs).toContainText('The Reds');
    await expect(gangs).toContainText('2 members');
    // coin in copper: a runic is 1,000,000, a gold 100
    const coin = roster.section('Carrying the most coin');
    await expect(coin.locator('li').first()).toContainText('Cidric');
    await expect(coin.locator('li').first()).toContainText('1,000,000');
    await expect(coin.locator('li').nth(1)).toContainText('500');
    await expect(coin.locator('a.pill', { hasText: 'Bobo' })).toBeVisible();

    // each name opens its card
    await roster.section('Highest levels').getByRole('link', { name: /Annabel/ }).click();
    await expect(page).toHaveURL(/#\/users\/Ann$/);
    await expect(app.card().title).toHaveText('Annabel');
  });

  test('its buttons go to gangs, bank books and the grid', async ({ app, api, page }) => {
    await seedPlayers(api);
    const roster = await new Players(app).open();
    await roster.root.getByRole('link', { name: 'Gangs' }).first().click();
    await expect(page).toHaveURL(/#\/gangs$/);
    await expect(app.list().count).toHaveText('1 gang');

    await new Players(app).open();
    await roster.root.getByRole('link', { name: 'Bank books' }).click();
    await expect(page).toHaveURL(/#\/bankbooks$/);
    await expect(app.list().count).toHaveText('2 bank books');

    await new Players(app).open();
    await roster.root.getByRole('link', { name: 'Every user in a grid' }).click();
    await expect(page).toHaveURL(/#\/users\?grid$/);
    await expect(page.getByRole('grid').or(page.locator('table')).first()).toContainText('Annabel');
  });

  test('Players stays its own place, apart from the Library', async ({ app, api, page }) => {
    await seedPlayers(api);
    await app.goto('#/users/Ann');
    await expect(page.locator('a.rail-item[aria-current=page]', { hasText: 'Players' })).toBeVisible();
    const players = new Players(app);
    await expect(players.tableTab('Gangs')).toBeVisible();
    await expect(page.getByRole('navigation', { name: 'Tables' }).getByRole('link', { name: 'Items' })).toHaveCount(0);
    await players.tableTab('Bank books').click();
    await expect(page).toHaveURL(/#\/bankbooks/);
  });
});

test.describe('users', () => {
  test.beforeEach(async ({ api }) => seedPlayers(api));

  test('the list finds users and its chips filter them', async ({ app }) => {
    await new Players(app).open();
    const list = app.list();
    await list.expectCount('3 users');
    await list.chip('In a gang').click();
    await expect(list.rows).toHaveCount(2);
    await list.chip('Mage').click();
    await expect(list.rows).toHaveCount(1);
    await expect(list.rows.first()).toContainText('Bobo');
    await list.chip('25–49').click();
    await expect(list.rows).toHaveCount(1);
    await expect(list.rows.first()).toContainText('Annabel');
    await list.chip('All').click();
    await list.find('Cidric');
    await expect(list.rows).toHaveCount(1);
    await list.row('Cidric').click();
    await expect(app.page).toHaveURL(/#\/users\/Cid$/);
  });

  test('editing a user saves it, and undo takes it back', async ({ app, api }) => {
    const card = await app.record('Users', ['Ann']);
    await expect(card.title).toHaveText('Annabel');
    await card.set('Level', 31);
    await card.set('Gold', 77);
    await card.save();
    const row = await api.row('Users', ['Ann']);
    expect(row.values['Level']).toBe(31);
    expect(row.values['Gold']).toBe(77);
    // added since publishing, so Changes still lists it as added
    expect(await api.changes()).toContainEqual(expect.objectContaining({ table: 'users', how: 'added', what: 'player Ann' }));

    await app.toast(/^Saved user Ann/).getByRole('button', { name: 'Undo' }).click();
    await expect(card.field('Level')).toHaveValue('30');
    expect((await api.row('Users', ['Ann'])).values['Level']).toBe(30);
  });

  test("a user's card shows their gang, that they lead it, and their bank books", async ({ app, page }) => {
    const card = await app.record('Users', ['Ann']);
    await expect(card.root.getByText('Leads it')).toBeVisible();
    await expect(card.root.getByText('12,345')).toBeVisible();
    await expect(card.root.getByText('12,445 copper in all, 50 owed.')).toBeVisible();
    await card.root.locator('a[href="#/bankbooks/Ann/8"]').click();
    await expect(page).toHaveURL(/#\/bankbooks\/Ann\/8$/);
    await expect(app.card().field('Balance')).toHaveValue('12345');

    const bob = await app.record('Users', ['Bob']);
    await expect(bob.root.getByText('Leads it')).toHaveCount(0);
    await expect(bob.root.getByText('No bank books.')).toBeVisible();
  });

  test('a gang the world lacks is a problem the card fixes', async ({ app, api }) => {
    const card = await app.record('Users', ['Cid']);
    await card.set('Gang', 'blues');
    await card.save();
    await expect(card.root.locator('.probs-pill')).toHaveText(/1 to look at/);
    await fixProblem(card, 'Take it out');
    await expect(card.field('Gang')).toHaveValue('');
    await card.save();
    expect(String((await api.row('Users', ['Cid'])).values['Gang'] ?? '').trim()).toBe('');
  });

  test('HP over its most is a problem the card fixes', async ({ app, api }) => {
    const card = await app.record('Users', ['Cid']);
    await card.set('Current HP', 99);
    await card.save();
    expect((await api.row('Users', ['Cid'])).values['HP']).toBe(99);
    await fixProblem(card, 'Make it 40');
    await expect(card.field('Current HP')).toHaveValue('40');
    await card.save();
    expect((await api.row('Users', ['Cid'])).values['HP']).toBe(40);
  });

  test('New adds a user by BBS name, and Delete removes one', async ({ app, api }) => {
    await new Players(app).open();
    const card = await app.list().create(['Dee']);
    await expect(app.page).toHaveURL(/#\/users\/Dee$/);
    await card.set('First Name', 'Deirdre');
    await card.save();
    expect((await api.row('Users', ['Dee'])).values['First Name']).toBe('Deirdre');

    await card.delete();
    expect(await api.rowIfAny('Users', ['Dee'])).toBeNull();
    await app.changes.undo();
    await expect.poll(() => api.rowIfAny('Users', ['Dee'])).not.toBeNull();
  });

  test('New takes a BBS name only as long as the game holds, and asks nothing before typing', async ({ app, page }) => {
    await new Players(app).open();
    await page.getByRole('button', { name: 'New' }).first().click();
    const name = page.getByLabel('BBS Name');
    await expect(name).toBeFocused();
    await expect(page.getByText('Fill in')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Add' })).toBeDisabled();
    await page.keyboard.type('Averyveryverylongbbsnamethatgoesonandon');
    expect((await name.inputValue()).length).toBe(30);
    await page.getByRole('button', { name: 'Add' }).click();
    await expect(page).toHaveURL(/#\/users\/Averyveryverylongbbsnamethatgo$/);
  });
});

test.describe("NMR's user tools", () => {
  test.beforeEach(async ({ api }) => seedPlayers(api));

  test('Revive gives back HP, mana and lives, takes the spells off, and moves them', async ({ app, api }) => {
    const players = new Players(app);
    const card = await app.record('Users', ['Bob']);
    const d = await players.tool(card, 'Revive…');
    await expect(d.title).toHaveText('Revive');
    await expect(d.tick(/Lives back to 9/)).toBeChecked();
    await expect(d.tick(/Clear the spells on them/)).toBeChecked();
    await d.root.locator('label.tick', { hasText: 'To the Halls of the Dead' }).locator('input').check();
    await d.button('Revive').click();
    await d.expectClosed();
    await expect(app.toast('Revived Bob')).toBeVisible();

    const v = (await api.row('Users', ['Bob'])).values;
    expect([v['HP'], v['Mana'], v['Lives'], v['Map Number'], v['Room Number']]).toEqual([80, 40, 9, 1, 2189]);
    expect(v['Spell Cast 0']).toBe(0);
    await expect(card.field('Lives')).toHaveValue('9');

    // one undo takes it all back
    await app.toast('Revived Bob').getByRole('button', { name: 'Undo' }).click();
    await expect.poll(async () => (await api.row('Users', ['Bob'])).values['Lives']).toBe(0);
    const back = (await api.row('Users', ['Bob'])).values;
    expect([back['HP'], back['Room Number'], back['Spell Cast 0']]).toEqual([BOB['HP'], BOB['Room Number'], BOB['Spell Cast 0']]);
  });

  test('Revive back along the trail, keeping lives', async ({ app, api }) => {
    const card = await app.record('Users', ['Bob']);
    const d = await new Players(app).tool(card, 'Revive…');
    await d.tick(/Lives back to 9/).uncheck();
    await d.root.locator('label.tick', { hasText: 'Back along their trail' }).locator('input[type=radio]').check();
    await d.root.getByLabel('Rooms back').fill('1');
    await d.button('Revive').click();
    await d.expectClosed();
    const v = (await api.row('Users', ['Bob'])).values;
    expect([v['HP'], v['Lives'], v['Map Number'], v['Room Number']]).toEqual([80, 0, 1, 1]);
  });

  test('Revive waits for unsaved changes to be saved or discarded', async ({ app, api }) => {
    const card = await app.record('Users', ['Bob']);
    await card.set('Level', 13);
    const d = await new Players(app).tool(card, 'Revive…');
    await d.button('Revive').click();
    await expect(d.error).toHaveText('Save or discard the card’s changes first.');
    expect((await api.row('Users', ['Bob'])).values['Lives']).toBe(0);
  });

  test('Copy User makes a new user with a first name of its own', async ({ app, api }) => {
    const card = await app.record('Users', ['Ann']);
    const d = await new Players(app).tool(card, 'Copy to another BBS name…');
    await d.line('BBS name').fill('Dee');
    await expect(d.root.getByText('Dee is not a user here yet')).toBeVisible();
    await d.button('Copy').click();
    await expect(d.error).toContainText('A new user needs a first name');
    await d.line('First name').fill('Deirdre');
    await d.button('Copy').click();
    await d.expectClosed();
    await expect(app.page).toHaveURL(/#\/users\/Dee$/);
    await expect(app.card().title).toHaveText('Deirdre');
    const v = (await api.row('Users', ['Dee'])).values;
    expect([v['First Name'], v['Level'], v['Gang'], v['Max HP']]).toEqual(['Deirdre', 30, 'reds', 300]);
    expect((await api.row('Users', ['Ann'])).values['First Name']).toBe('Annabel');
  });

  test('Copy User onto a user already there keeps their first name', async ({ app, api }) => {
    const card = await app.record('Users', ['Ann']);
    const d = await new Players(app).tool(card, 'Copy to another BBS name…');
    await d.line('BBS name').fill('Cid');
    await expect(d.root.getByText('Cid is a user already')).toBeVisible();
    await d.button('Copy').click();
    await d.expectClosed();
    await expect(app.page).toHaveURL(/#\/users\/Cid$/);
    const v = (await api.row('Users', ['Cid'])).values;
    expect([v['First Name'], v['Level'], v['Race'], v['Class']]).toEqual(['Cidric', 30, 1, 1]);
  });

  test('Copy User to the same name is refused', async ({ app }) => {
    const card = await app.record('Users', ['Ann']);
    const d = await new Players(app).tool(card, 'Copy to another BBS name…');
    await d.line('BBS name').fill('Ann');
    await d.button('Copy').click();
    await expect(d.error).toHaveText('That is this user.');
  });

  test("Export, then Import into another user, carries the character but not their name", async ({ app, api }) => {
    const players = new Players(app);
    const ann = await app.record('Users', ['Ann']);
    const out = await players.tool(ann, 'Export the character');
    const text = await out.text.inputValue();
    expect(text).toMatch(/^BBSName:Ann$/m);
    expect(text).toMatch(/^Level:30$/m);
    expect(text).toMatch(/^FirstName:Annabel$/m);
    await out.root.getByRole('button', { name: 'Close' }).click();
    await out.expectClosed();

    const cid = await app.record('Users', ['Cid']);
    const d = await players.tool(cid, 'Import a character…');
    await expect(d.tick('Character name')).not.toBeChecked();
    await d.paste(text);
    await d.button('Import').click();
    await d.expectClosed();
    await expect(app.toast(/^Import: \d+ fields? filled in/)).toBeVisible();
    await expect(cid.field('Level')).toHaveValue('30');
    await expect(cid.field('First Name')).toHaveValue('Cidric');
    // nothing is written until Save
    expect((await api.row('Users', ['Cid'])).values['Level']).toBe(5);
    await cid.save();
    const v = (await api.row('Users', ['Cid'])).values;
    expect([v['First Name'], v['Level'], v['Race'], v['Class'], v['Max HP']]).toEqual(['Cidric', 30, 1, 1, 300]);
    // the gang, lives and coins came only with their boxes ticked
    expect(String(v['Gang'] ?? '').trim()).toBe('');
    expect(v['Lives']).toBe(3);
  });

  test('Paste stats reads a stat capture into the card', async ({ app, api }) => {
    const card = await app.record('Users', ['Cid']);
    const d = await new Players(app).tool(card, 'Paste stats…');
    await d.button('Read it in').click();
    await expect(d.error).toHaveText('Paste the capture first.');
    await d.paste(
      [
        'Name: Cidric                           Lives/CP:      7/12',
        'Race: Elf         Exp: 1234567         Perception:     50',
        'Class: Mage       Level: 8             Stealth:        20',
        'Hits:    55/55    Armour Class:  10/0  Thievery:        0',
        'Mana:    20/20                         Traps:           0',
        'Strength:  50     Agility: 40          Tracking:        0',
        'Intellect: 45     Health:  55          Martial Arts:   10',
        'Willpower: 60     Charm:   35          MagicRes:       40',
      ].join('\n'),
    );
    await d.button('Read it in').click();
    await d.expectClosed();
    await expect(app.toast(/^Paste stats: \d+ fields filled in/)).toBeVisible();
    await card.save();
    const v = (await api.row('Users', ['Cid'])).values;
    expect({ race: v['Race'], cls: v['Class'], level: v['Level'], exp: v['Exp'], hp: v['HP'], mana: v['Mana'], lives: v['Lives'], cp: v['CP'] }).toEqual({
      race: 5, cls: 12, level: 8, exp: 1234567, hp: 55, mana: 20, lives: 7, cp: 12,
    });
    expect([v['Base STR'], v['STR'], v['Base INT'], v['Base WIL'], v['Base HEA'], v['Base AGL'], v['Base CHM']]).toEqual([50, 50, 45, 60, 55, 40, 35]);
  });

  test('Paste inventory reads items, worn, keys and coins, asking which key it is', async ({ app, api }) => {
    const card = await app.record('Users', ['Cid']);
    const d = await new Players(app).tool(card, 'Paste inventory…');
    await d.paste(
      'You are carrying 5 gold crowns, 3 silver nobles, 2 torch, chainmail hauberk (Torso), dagger (Weapon Hand)\n' +
        'You have the following keys:  silver key.\n' +
        'Wealth: 530 copper farthings',
    );
    await d.button('Replace theirs').click();
    // two items are called "silver key" (1044 and 1557)
    await d.choose('silverkey', 1557);
    await d.button('Use these').click();
    await d.expectClosed();
    await card.save();
    const v = (await api.row('Users', ['Cid'])).values;
    // worn items go in first, then the rest, in item-number order
    expect([v['Item 0'], v['Item 1'], v['Item 2'], v['Item 3'], v['Item 4']]).toEqual([14, 68, 175, 175, 0]);
    expect([v['Worn 0'], v['Weapon']]).toEqual([14, 68]);
    expect([v['Key 0'], v['Key 0 Uses'], v['Key 1']]).toEqual([1557, 1, 0]);
    expect([v['Gold'], v['Silver'], v['Copper']]).toEqual([5, 3, 530]);
  });

  test('Paste spellbook reads the spells, asking which it is when two share a name', async ({ app, api }) => {
    await api.save('Users', ['Cid'], { 'Spellbook 0': 2 });
    const card = await app.record('Users', ['Cid']);
    const d = await new Players(app).tool(card, 'Paste spellbook…');
    await d.paste(['You have the following spells:', 'Level Mana Short Spell Name', '    1    2  mmis magic missile', '    5    3  minh minor healing'].join('\n'));
    await d.button('Add to theirs').click();
    await d.choose('minor healing', 219);
    await d.button('Use these').click();
    await d.expectClosed();
    await card.save();
    const v = (await api.row('Users', ['Cid'])).values;
    expect([v['Spellbook 0'], v['Spellbook 1'], v['Spellbook 2'], v['Spellbook 3']]).toEqual([2, 1, 219, 0]);
  });
});

test.describe('gangs', () => {
  test.beforeEach(async ({ api }) => seedPlayers(api));

  test("a gang's card lists who is in it and fixes its count", async ({ app, api }) => {
    const card = await app.record('Gangs', ['reds']);
    await expect(card.title).toHaveText('The Reds');
    const who = card.root.locator('ul.who li');
    await expect(who).toHaveCount(2);
    await expect(who.first()).toContainText('Annabel');
    await expect(who.first()).toContainText('Leader');
    await expect(card.root.getByText('The gang counts 1 member; 2 users name it.')).toBeVisible();
    await card.root.getByRole('button', { name: 'Make it 2' }).click();
    await expect(card.field('Members')).toHaveValue('2');
    await card.save();
    expect((await api.row('Gangs', ['reds'])).values['Members']).toBe(2);
    await expect(card.root.getByText(/The gang counts/)).toHaveCount(0);
  });

  test('a new leader moves the crown', async ({ app, api }) => {
    const card = await app.record('Gangs', ['reds']);
    await card.set('Leader', 'Bob');
    await card.save();
    expect((await api.row('Gangs', ['reds'])).values['Leader']).toBe('Bob');
    await expect(card.root.locator('ul.who li').first()).toContainText('Bobo');
    await expect(card.root.locator('ul.who li', { hasText: 'Bobo' })).toContainText('Leader');

    const ann = await app.record('Users', ['Ann']);
    await expect(ann.root.getByText('Leads it')).toHaveCount(0);
    const bob = await app.record('Users', ['Bob']);
    await expect(bob.root.getByText('Leads it')).toBeVisible();
  });

  test('a leader who is not among them is pointed out', async ({ app }) => {
    const card = await app.record('Gangs', ['reds']);
    await card.set('Leader', 'Zed');
    await expect(card.root.getByText('Its leader, Zed, is not among them.')).toBeVisible();
  });

  test('New adds a gang, users join it, and Delete removes it', async ({ app, api }) => {
    await app.goto(recordHash('Gangs'));
    const card = await app.list().create(['blues']);
    await card.set('Display Name', 'The Blues');
    await card.set('Leader', 'Cid');
    await card.save();
    expect((await api.row('Gangs', ['blues'])).values['Display Name']).toBe('The Blues');
    await expect(card.root.getByText('No user names this gang.')).toBeVisible();

    const cid = await app.record('Users', ['Cid']);
    await cid.set('Gang', 'blues');
    await cid.save();
    await expect(cid.root.getByText('Leads it')).toBeVisible();
    await expect(cid.root.locator('.probs-pill')).toHaveCount(0);

    const gang = await app.record('Gangs', ['blues']);
    await expect(gang.root.locator('ul.who li')).toHaveCount(1);
    await gang.delete();
    expect(await api.rowIfAny('Gangs', ['blues'])).toBeNull();
  });
});

test.describe('bank books', () => {
  test.beforeEach(async ({ api }) => seedPlayers(api));

  test("a bank book's card says whose it is and saves its balance", async ({ app, api }) => {
    const card = await app.record('BankBooks', ['Ann', 8]);
    await expect(card.root.getByText('Belongs to')).toBeVisible();
    await expect(card.root.getByText('Bank of Godfrey')).toBeVisible();
    await card.set('Balance', 20000);
    await card.set('Owed', 25);
    await card.save();
    const v = (await api.row('BankBooks', ['Ann', 8])).values;
    expect([v['Amount'], v['Loan']]).toEqual([20000, 25]);

    const ann = await app.record('Users', ['Ann']);
    await expect(ann.root.getByText('20,100 copper in all, 75 owed.')).toBeVisible();
    const roster = await new Players(app).open();
    await expect(roster.says).toContainText('holding 20,100 copper');
  });

  test('New adds a bank book, keyed by BBS name and bank', async ({ app, api }) => {
    await app.goto(recordHash('BankBooks'));
    const list = app.list();
    await list.expectCount('2 bank books');
    const card = await list.create(['Cid', 116]);
    await expect(app.page).toHaveURL(/#\/bankbooks\/Cid\/116$/);
    await card.set('Balance', 999);
    await card.save();
    expect((await api.row('BankBooks', ['Cid', 116])).values['Amount']).toBe(999);
    await list.expectCount('3 bank books');

    const cid = await app.record('Users', ['Cid']);
    await expect(cid.root.getByText('Lost City Bank')).toBeVisible();
    await expect(cid.root.getByText('999')).toBeVisible();
  });

  test('deleting a bank book, and undo puts it back', async ({ app, api }) => {
    const card = await app.record('BankBooks', ['Ann', 83]);
    await card.delete();
    expect(await api.rowIfAny('BankBooks', ['Ann', 83])).toBeNull();
    const ann = await app.record('Users', ['Ann']);
    await expect(ann.root.getByText('Rhudaur Bank')).toHaveCount(0);
    await app.changes.undo();
    await expect.poll(() => api.rowIfAny('BankBooks', ['Ann', 83])).not.toBeNull();
  });
});
