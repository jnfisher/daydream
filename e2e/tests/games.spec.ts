// Picking a game: what the Worlds page finds (Worldgroup's .DAT files, MBBSEmu's .db files,
// silvermere, a realm folder), opening each into its working copy, switching between them
// without losing edits, reading a game again, typing a folder or a database, whether a game
// runs, and what an access token allows.
import fs from 'node:fs';
import path from 'node:path';
import { expect, test } from '../harness/fixtures';
import { FakeGame, hashDir, hashFile, putMbbsemu, putSilvermere, putWorldgroup, stockVirDir, WorldPill, Worlds } from '../harness/games';

const same = (a: string, b: string) => path.resolve(a) === path.resolve(b);

test.describe('with no game open', () => {
  test.use({ worldOptions: { noRealm: true } });

  test('the world pill asks for a world, and offers no Publish', async ({ page }) => {
    await page.goto('/#/worlds');
    const pill = new WorldPill(page);
    await expect(pill.button).toContainText('No world open');
    await expect(pill.button).toContainText('Pick one to edit');
    await expect(pill.button).not.toContainText('realm folder');
    await pill.open();
    await expect(pill.pop.getByRole('link', { name: /Publish/ })).toHaveCount(0);
    await expect(pill.pop.getByRole('link', { name: /Open a world/ })).toBeVisible();
  });

  test('the picker is the page until a game is open, and opening one lands on its Home', async ({ page, api, world }) => {
    // any link goes to the picker while nothing is open
    await page.goto('/#/items/14');
    await expect(page).toHaveURL(/#\/worlds$/);
    const worlds = new Worlds(page);
    await worlds.loaded();
    await expect(worlds.lede).toHaveText(/Daydream found one game on this computer/);

    const stock = worlds.card('stock');
    await expect(stock.state).toHaveText('realm folder');
    await expect(stock.what).toHaveText('realm folder');
    await expect(stock.location).toHaveText(world.realm);
    await expect(stock.openNow).toHaveCount(0);
    // a realm folder is edited where it is: nothing to read again
    await expect(stock.readAgainButton).toHaveCount(0);
    // the search folder it was found in
    await expect(worlds.looked.filter({ hasText: world.games })).toContainText('Given with --search');
    await expect(worlds.looked.filter({ hasText: world.games })).toContainText('found stock');
    expect((await api.games()).current).toBeNull();

    await stock.open();
    await worlds.expectHome('stock (realm folder), a realm folder.');
    const listing = await api.games();
    expect(same(listing.current!.realm_dir, world.realm)).toBe(true);
    expect(listing.current!.kind).toBe('db');
    expect(listing.games.find((g) => g.current)?.label).toBe('stock (realm folder)');
    // the top bar says what it is: a folder edited where it is, not a game's own files
    const pill = new WorldPill(page);
    await expect(pill.button).toContainText('A realm folder');
    await pill.open();
    await expect(pill.pop).toContainText('A realm folder, edited where it is.');
    await page.keyboard.press('Escape');

    // now the picker marks it open, and links work
    await worlds.goto();
    await expect(stock.openNow).toBeVisible();
    await expect(stock.root.getByRole('link', { name: 'Go to its Home' })).toBeVisible();
    await page.goto('/#/items/14');
    await expect(page.locator('article.rcard')).toHaveAttribute('aria-label', 'Item 14');
  });
});

test.describe('finding games', () => {
  test.use({
    worldOptions: {
      prepare: ({ games }) => {
        putWorldgroup(games);
        putMbbsemu(games);
        putSilvermere(games);
        // a game a level down is found too
        putWorldgroup(path.join(games, 'bbs'), 'OLDBBS');
        // one stray WCC file is not a game, nor is an empty folder
        fs.mkdirSync(path.join(games, 'stray'));
        fs.copyFileSync(path.join(games, 'WGSERV', 'WCCITEMS.DAT'), path.join(games, 'stray', 'WCCITEMS.DAT'));
        fs.mkdirSync(path.join(games, 'empty'));
      },
    },
  });

  test('every kind of game is found and shown for what it is', async ({ page, api, world }) => {
    const listing = await api.games();
    const byLabel = Object.fromEntries(listing.games.map((g) => [g.label, g]));
    // the realm being served is listed too, as the one open
    expect(Object.keys(byLabel).sort()).toEqual(['MBBSEmu (MBBSEmu, .db files)', 'OLDBBS (Worldgroup)', 'WGSERV (Worldgroup)', 'realm (realm folder)', 'silvermere']);
    expect(byLabel['realm (realm folder)']).toMatchObject({ kind: 'db', live: false, current: true });
    expect(byLabel['WGSERV (Worldgroup)']).toMatchObject({ kind: 'wcc', live: false, copy: null, current: false });
    expect(byLabel['MBBSEmu (MBBSEmu, .db files)']).toMatchObject({ kind: 'db', live: true, copy: null });
    expect(byLabel['silvermere']).toMatchObject({ kind: 'silvermere', live: false });
    expect(byLabel['silvermere']!.found_by).toBe(path.join(world.games, 'silvermere', 'silvermere.toml'));
    expect(byLabel['silvermere']!.location).toContain(path.join(world.games, 'silvermere', 'data', 'silvermere.db'));
    expect(listing.current?.realm_dir && same(listing.current.realm_dir, world.realm)).toBe(true);

    const worlds = new Worlds(page);
    await worlds.goto();
    await expect(worlds.lede).toHaveText(/Daydream found 5 games on this computer/);
    // the open one first
    expect((await worlds.names())[0]).toBe('realm');
    await expect(worlds.card('realm').openNow).toBeVisible();
    await expect(worlds.card('realm').state).toHaveText('realm folder');
    expect((await worlds.names()).sort()).toEqual(['MBBSEmu', 'OLDBBS', 'WGSERV', 'realm', 'silvermere']);
    await expect(worlds.card('WGSERV').what).toHaveText('Worldgroup');
    await expect(worlds.card('WGSERV').meta).toContainText('Edited in a working copy while the game runs');
    await expect(worlds.card('WGSERV').location).toHaveText(path.join(world.games, 'WGSERV'));
    await expect(worlds.card('MBBSEmu').what).toHaveText('MBBSEmu, .db files');
    await expect(worlds.card('MBBSEmu').meta).toContainText('Publish writes it into the game’s .db files with the game stopped');
    await expect(worlds.card('silvermere').what).toHaveText('silvermere');
    await expect(worlds.card('silvermere').meta).toContainText('Publish writes it into silvermere');
    // each game's state is asked for: none runs
    for (const name of ['WGSERV', 'OLDBBS', 'MBBSEmu', 'silvermere']) await expect(worlds.card(name).state).toHaveText(/stopped/, { timeout: 20_000 });
    // nothing opened yet, so nothing to read again
    await expect(worlds.root.getByRole('button', { name: 'Read again' })).toHaveCount(0);

    const searched = worlds.looked.filter({ hasText: world.games }).first();
    await expect(searched).toContainText('Given with --search');
    await expect(searched).toContainText(/found .*WGSERV/);
    await expect(worlds.looked.filter({ hasText: 'Working copies of games opened before' })).toContainText('none yet');
    // with no token, any folder or database may be typed
    await expect(worlds.folderInput).toBeVisible();
    await expect(worlds.databaseInput).toBeVisible();
    await expect(worlds.otherCard).toContainText(`Working copies are kept in ${world.home}`);
  });

  test('Look again finds a game added since', async ({ page, api, world }) => {
    const worlds = new Worlds(page);
    await worlds.goto();
    await expect(worlds.cards).toHaveCount(5);
    putWorldgroup(world.games, 'NEWGAME');
    // the listing is remembered until Daydream looks again
    await page.reload();
    await worlds.loaded();
    await expect(worlds.cards).toHaveCount(5);
    await worlds.lookAgain();
    await expect(worlds.cards).toHaveCount(6);
    await expect(worlds.card('NEWGAME').what).toHaveText('Worldgroup');
    expect((await api.games()).games.map((g) => g.label)).toContain('NEWGAME (Worldgroup)');
  });
});

test.describe('opening and switching', () => {
  test.use({
    worldOptions: {
      prepare: ({ games }) => {
        putWorldgroup(games);
        putMbbsemu(games);
      },
    },
  });

  test('a Worldgroup game opens into a working copy, and its own .DAT files are left alone', async ({ page, api, app, world }) => {
    const wg = path.join(world.games, 'WGSERV');
    const before = hashDir(wg);
    const worlds = new Worlds(page);
    await worlds.goto();
    await worlds.card('WGSERV').open();
    await worlds.expectHome('WGSERV (Worldgroup), a MajorMUD game in WCC .DAT files');

    const cur = (await api.games()).current!;
    expect(cur).toMatchObject({ kind: 'wcc', label: 'WGSERV (Worldgroup)', live: false, copy: true });
    // the working copy is in the workspace, not the game's folder
    expect(cur.realm_dir.startsWith(world.home)).toBe(true);
    expect(fs.existsSync(path.join(cur.realm_dir, 'WCCITEMS.db'))).toBe(true);
    expect((await api.row('Items', [14])).values['Name']).toBe('chainmail hauberk');

    // the top bar's pill names it
    const pill = new WorldPill(page);
    await expect(pill.button).toContainText('WGSERV (Worldgroup)');
    await expect(pill.button).toContainText('MajorMUD (.DAT files)');
    await pill.open();
    await expect(pill.pop).toContainText('Edited in a working copy while the game runs');
    await expect(pill.pills.filter({ hasText: 'waiting' })).toHaveText('0 changes waiting');

    // an edit goes into the copy only
    const card = await app.record('Items', [14]);
    await card.set('AC', 181);
    await card.save();
    expect((await api.row('Items', [14])).values['AC']).toBe(181);
    expect(hashDir(wg)).toEqual(before);

    // Worlds shows it open, with its copy
    await worlds.goto();
    const c = worlds.card('WGSERV');
    await expect(c.openNow).toBeVisible();
    await expect(c.meta).toContainText(/Working copy read /);
    await expect(c.readAgainButton).toBeVisible();
    // the open one comes first
    expect((await worlds.names())[0]).toBe('WGSERV');
    const listed = (await api.games()).games.find((g) => g.label === 'WGSERV (Worldgroup)')!;
    expect(listed.copy && same(listed.copy.dir, cur.realm_dir)).toBe(true);
    await expect(worlds.looked.filter({ hasText: 'Working copies of games opened before' })).toContainText('WGSERV');
  });

  test('switching games keeps each one’s edits', async ({ page, api, app }) => {
    const worlds = new Worlds(page);
    await api.openGame({ id: (await api.games()).games.find((g) => g.kind === 'wcc')!.id });
    await api.save('Items', [14], { AC: 181 });
    expect(await api.changes()).toHaveLength(1);

    // over to MBBSEmu: its own world, nothing waiting
    await worlds.goto();
    await worlds.card('MBBSEmu').open();
    await worlds.expectHome('MBBSEmu (MBBSEmu, .db files), a MajorMUD game in MBBSEmu .db files');
    await app.changes.expectCount(0);
    expect((await api.row('Items', [14])).values['AC']).toBe(180);
    await api.save('Items', [14], { AC: 3 });
    // saved behind the page's back: it shows once read again
    await page.reload();
    await app.changes.expectCount(1);

    // and back: the first copy still has its edit
    await worlds.goto();
    await worlds.card('WGSERV').open();
    await worlds.expectHome('WGSERV (Worldgroup)');
    expect((await api.row('Items', [14])).values['AC']).toBe(181);
    await app.changes.expectCount(1);
    const card = await app.record('Items', [14]);
    expect(await card.value('AC')).toBe('181');

    // and MBBSEmu's too
    await worlds.goto();
    await worlds.card('MBBSEmu').open();
    await worlds.expectHome('MBBSEmu');
    expect((await api.row('Items', [14])).values['AC']).toBe(3);
  });

  test('an MBBSEmu game is edited in a working copy, and its own .db files are left alone', async ({ page, api, world }) => {
    const emu = path.join(world.games, 'MBBSEmu');
    const before = hashFile(path.join(emu, 'WCCITEMS.db'));
    await api.openGame({ id: (await api.games()).games.find((g) => g.kind === 'db')!.id });
    const cur = (await api.games()).current!;
    // its own files had a game on them: the copy is worked on, and is not live
    expect(cur).toMatchObject({ kind: 'db', live: false, copy: true });
    expect(same(cur.realm_dir, emu)).toBe(false);
    expect(cur.realm_dir.startsWith(world.home)).toBe(true);
    await api.save('Items', [14], { AC: 99 });
    expect(hashFile(path.join(emu, 'WCCITEMS.db'))).toBe(before);

    await page.goto('/#/home');
    const pill = new WorldPill(page);
    await expect(pill.button).toContainText('MBBSEmu');
    await expect(pill.button).toContainText('MajorMUD (.db files)');
    await expect(pill.button).not.toContainText('live files');
    await pill.open();
    await expect(pill.pop).toContainText('Publish writes it into the game’s .db files with the game stopped');
    await expect(pill.pills.filter({ hasText: 'Live files' })).toHaveCount(0);
  });

  test('Read again replaces the working copy, setting the edits aside; Keep my copy does nothing', async ({ page, api, app }) => {
    const wcc = (await api.games()).games.find((g) => g.kind === 'wcc')!;
    await api.openGame({ id: wcc.id });
    const dir = (await api.games()).current!.realm_dir;
    await api.save('Items', [14], { AC: 181 });

    const worlds = new Worlds(page);
    await worlds.goto();
    const c = worlds.card('WGSERV');
    await c.readAgain('keep');
    await expect(c.root.getByRole('group', { name: 'Read the game again' })).toHaveCount(0);
    expect((await api.row('Items', [14])).values['AC']).toBe(181);

    await c.readAgain('replace');
    await worlds.expectHome('WGSERV');
    expect((await api.row('Items', [14])).values['AC']).toBe(180);
    await app.changes.expectCount(0);
    expect(await api.changes()).toEqual([]);
    // the edits are set aside beside it
    expect(fs.existsSync(`${dir}.previous`)).toBe(true);
    expect(same((await api.games()).current!.realm_dir, dir)).toBe(true);
  });

  test('a running game shows running, on its card and in the top bar', async ({ page, api, world }) => {
    test.skip(process.platform === 'win32', 'the stand-in game is a copy of sleep');
    const wg = path.join(world.games, 'WGSERV');
    const worlds = new Worlds(page);
    await worlds.goto();
    await expect(worlds.card('WGSERV').state).toHaveText(/stopped/);

    const game = new FakeGame(wg, 'WGSERVER');
    try {
      const id = (await api.games()).games.find((g) => g.label === 'WGSERV (Worldgroup)')!.id;
      await expect.poll(async () => (await api.get(`/api/games/status?id=${id}`)).running).toBe(true);
      const status = await api.get(`/api/games/status?id=${id}`);
      expect(status.by).toContain(`process ${game.pid}`);

      await page.reload();
      await worlds.loaded();
      await expect(worlds.card('WGSERV').state).toHaveText('running');
      await expect(worlds.card('WGSERV').state).toHaveAttribute('title', new RegExp(`process ${game.pid}`));
      // a working copy plays on while the game runs: it can still be opened
      await worlds.card('WGSERV').open();
      await worlds.expectHome('WGSERV');
      await expect(page.locator('.home .hero .say p')).toContainText('The game is running');
      await expect(page.locator('.home .hero .say p')).toContainText('so stop it before you publish');
      const pill = new WorldPill(page);
      await expect(pill.button).toContainText('running');
      await pill.open();
      await expect(pill.pills.filter({ hasText: 'Running' })).toContainText(`process ${game.pid}`);
    } finally {
      await game.stop();
    }
    await expect.poll(async () => (await api.get('/api/games/status?id=current')).running).toBe(false);
  });
  test('MBBSEmu running on its folder shows running; one elsewhere only warns', async ({ page, api, world }) => {
    test.skip(process.platform === 'win32', 'the stand-in game is a copy of sleep');
    const emu = path.join(world.games, 'MBBSEmu');
    const other = path.join(world.dir, 'another-bbs');
    fs.mkdirSync(other);
    const id = (await api.games()).games.find((g) => g.kind === 'db' && g.live)!.id;
    const worlds = new Worlds(page);

    // an MBBSEmu in another folder: this game may still be stopped, but Daydream says it saw one
    const elsewhere = new FakeGame(other, 'MBBSEmu');
    try {
      await expect.poll(async () => (await api.get(`/api/games/status?id=${id}`)).elsewhere.join(';')).toContain(`process ${elsewhere.pid}`);
      expect((await api.get(`/api/games/status?id=${id}`)).running).toBe(false);
      await worlds.goto();
      await expect(worlds.card('MBBSEmu').state).toHaveText('stopped here');
      await expect(worlds.card('MBBSEmu').state).toHaveAttribute('title', new RegExp(`Running elsewhere on this computer: .*process ${elsewhere.pid}`));
    } finally {
      await elsewhere.stop();
    }

    const game = new FakeGame(emu, 'MBBSEmu');
    try {
      await expect.poll(async () => (await api.get(`/api/games/status?id=${id}`)).running).toBe(true);
      await worlds.goto();
      await expect(worlds.card('MBBSEmu').state).toHaveText('running');
      // its working copy is still edited while it runs
      await worlds.card('MBBSEmu').open();
      await worlds.expectHome('MBBSEmu');
      await expect(page.locator('.home .hero .say p')).toContainText('The game is running');
      await api.save('Items', [14], { AC: 77 });
      expect((await api.row('Items', [14])).values['AC']).toBe(77);
    } finally {
      await game.stop();
    }
  });
});

test.describe('how Worlds looks', () => {
  test.use({
    worldOptions: {
      prepare: ({ games }) => {
        putWorldgroup(games);
        putMbbsemu(games);
      },
    },
  });

  test('in Starlight', async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('dd-theme', 'starlight'));
    const worlds = new Worlds(page);
    await worlds.goto();
    await expect(worlds.cards).toHaveCount(3);
    // the page is drawn dark: its cards are not white
    const bg = await worlds.card('WGSERV').root.evaluate((e) => getComputedStyle(e).backgroundColor);
    const [r, g, b] = bg.match(/\d+/g)!.map(Number);
    expect(r! + g! + b!, bg).toBeLessThan(300);
  });

  test.describe('on a phone', () => {
    test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });

    test('cards stack, nothing runs off the side, and a game opens', async ({ page, api }) => {
      const worlds = new Worlds(page);
      await worlds.goto();
      await expect(worlds.cards).toHaveCount(3);
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      expect(overflow).toBeLessThanOrEqual(0);
      const boxes = await Promise.all([worlds.card('WGSERV').root, worlds.card('MBBSEmu').root].map((l) => l.boundingBox()));
      // one column: the cards are as wide as each other and one above the other
      expect(Math.abs(boxes[0]!.x - boxes[1]!.x)).toBeLessThan(2);
      expect(boxes[0]!.width).toBeLessThanOrEqual(390);
      await worlds.card('WGSERV').open();
      await worlds.expectHome('WGSERV');
      expect((await api.games()).current?.kind).toBe('wcc');
    });
  });
});

test.describe('silvermere', () => {
  test.use({ worldOptions: { noRealm: true, prepare: ({ games }) => void putSilvermere(games) } });

  test('silvermere’s database opens into a working copy of its world', async ({ page, api, world }) => {
    test.skip(!stockVirDir(), 'a silvermere working copy is laid out from the stock package, which is not here');
    const db = path.join(world.games, 'silvermere', 'data', 'silvermere.db');
    const before = hashFile(db);
    const worlds = new Worlds(page);
    await worlds.goto();
    const sm = worlds.card('silvermere');
    await expect(sm.state).toHaveText('stopped', { timeout: 20_000 });
    await sm.open();
    await worlds.expectHome('silvermere, a silvermere server');

    const cur = (await api.games()).current!;
    expect(cur).toMatchObject({ kind: 'silvermere', label: 'silvermere', copy: true });
    expect(cur.realm_dir.startsWith(world.home)).toBe(true);
    expect((await api.row('Items', [14])).values['Name']).toBe('chainmail hauberk');
    expect((await api.row('Monsters', [1])).values['Name']).toBe('giant rat');
    // an edit waits in the copy; silvermere's database is untouched until publishing
    await api.save('Items', [14], { AC: 181 });
    expect(hashFile(db)).toBe(before);

    const pill = new WorldPill(page);
    await expect(pill.button).toContainText('silvermere');
    await pill.open();
    await expect(pill.pop).toContainText('Edited in a working copy while silvermere runs');
  });
});

test.describe('typing a folder or a database', () => {
  test.use({
    worldOptions: {
      noRealm: true,
      prepare: ({ dir }) => {
        // outside the searched folder: only typing it finds it
        const elsewhere = path.join(dir, 'elsewhere');
        putWorldgroup(elsewhere, 'BBS');
        fs.mkdirSync(path.join(elsewhere, 'nothing'));
        fs.writeFileSync(path.join(elsewhere, 'nothing', 'readme.txt'), 'no game here');
      },
    },
  });

  test('a typed folder opens; a wrong one says why', async ({ page, api, world }) => {
    const elsewhere = path.join(world.dir, 'elsewhere');
    const worlds = new Worlds(page);
    await worlds.goto();
    expect(await worlds.names()).toEqual(['stock']);

    // the Open button waits for something typed
    await expect(worlds.otherCard.getByRole('button', { name: 'Open' }).first()).toBeDisabled();

    await worlds.openTyped(path.join(elsewhere, 'missing'));
    await expect(worlds.typedError()).toContainText('not a folder');
    await worlds.openTyped(path.join(elsewhere, 'nothing'));
    await expect(worlds.typedError()).toContainText('no MajorMUD files (WCC*.DAT, WCC*.VIR or WCC*.db) in it');
    expect((await api.games()).current).toBeNull();

    await worlds.openTyped(path.join(elsewhere, 'BBS'));
    await worlds.expectHome('BBS (Worldgroup)');
    const cur = (await api.games()).current!;
    expect(cur).toMatchObject({ kind: 'wcc', label: 'BBS (Worldgroup)', copy: true });
    expect(cur.location).toBe(path.join(elsewhere, 'BBS'));
    expect((await api.row('Items', [14])).values['AC']).toBe(180);
  });

  test('a typed silvermere database opens', async ({ page, api, world }) => {
    test.skip(!stockVirDir(), 'a silvermere working copy is laid out from the stock package, which is not here');
    const { db } = putSilvermere(path.join(world.dir, 'elsewhere'), 'sm');
    const worlds = new Worlds(page);
    await worlds.goto();
    await worlds.openTyped(db, 'silvermere');
    await worlds.expectHome('silvermere');
    expect((await api.games()).current).toMatchObject({ kind: 'silvermere' });
    expect((await api.row('Monsters', [1])).values['Name']).toBe('giant rat');
  });

  test('a typed database that is not silvermere’s says why', async ({ page, api, world }) => {
    const worlds = new Worlds(page);
    await worlds.goto();
    await worlds.openTyped(path.join(world.dir, 'elsewhere', 'nothing', 'readme.txt'), 'silvermere');
    // said at once, not after the database pool gives up half a minute on
    await expect(worlds.typedError('silvermere')).toContainText('not a SQLite database file', { timeout: 5_000 });
    expect((await api.games()).current).toBeNull();
  });
});

test.describe('with an access token', () => {
  const token = 'e2e-token-0123456789abcdef';
  test.use({ worldOptions: { noRealm: true, args: ['--token', token], prepare: ({ games }) => void putWorldgroup(games) } });

  test('signing in shows only the games found, and opens them', async ({ page, world }) => {
    await page.goto('/');
    await expect(page).toHaveURL(/\/login/);
    await page.getByLabel('Access token').fill('not the token at all');
    await page.getByRole('button', { name: 'Sign in' }).click();
    await expect(page.locator('p.error')).toBeVisible();
    await page.getByLabel('Access token').fill(token);
    await page.getByRole('button', { name: 'Sign in' }).click();

    const worlds = new Worlds(page);
    await expect(page).toHaveURL(/#\/worlds$/);
    await worlds.loaded();
    expect((await worlds.names()).sort()).toEqual(['WGSERV', 'stock']);
    // no typing a folder in: only what Daydream found
    await expect(worlds.folderInput).toHaveCount(0);
    await expect(worlds.otherCard).toContainText('reached with an access token, so it opens only the games it found itself');

    // the API without the token is refused, and typed folders even with it
    expect((await fetch(`${world.url}/api/games`)).status).toBe(401);
    const typed = await fetch(`${world.url}/api/games/open`, {
      method: 'POST',
      headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json' },
      body: JSON.stringify({ kind: 'folder', location: path.join(world.games, 'WGSERV') }),
    });
    expect(typed.ok).toBe(false);

    await worlds.card('WGSERV').open();
    await worlds.expectHome('WGSERV (Worldgroup)');
  });
});
