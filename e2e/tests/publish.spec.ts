// Publishing from the Publish page into real games, and the Workshop's ways out (WCC files, the
// MME export), each checked in the target afterwards: silvermere's own database and telnet, the
// WCC files read anew, the downloaded file.
//
// silvermere's tests need its binary (SILVERMERE_BIN, or a release under
// ~/.cache/daydream/silvermere) and the stock package zip; WCC tests need stock .DAT files
// (DAYDREAM_E2E_DATS) or the stock package Daydream unpacks. Each skips, saying why, without.
import fs from 'node:fs';
import path from 'node:path';
import { expect, test as base } from '../harness/fixtures';
import {
  ADMIN_TOKEN,
  PublishPage,
  Telnet,
  fakeHost,
  oneSilvermereAtATime,
  openGame,
  readPlan,
  reread,
  silvermere,
  wcc,
  wccWithUpdate,
  type Silvermere,
} from '../harness/publish';

const NAME = 'e2e published hauberk';

const test = base.extend<{ publish: PublishPage; sm: Silvermere }>({
  publish: async ({ page }, use) => use(new PublishPage(page)),
  // a real silvermere in the test's games folder, opened in Daydream (which reads it stopped),
  // then started; stopped after the test, whichever process runs it by then
  sm: async ({ world, api }, use) => {
    const sm = await silvermere(world.games);
    test.skip(!sm, 'needs silvermere (SILVERMERE_BIN or ~/.cache/daydream/silvermere) and the stock package zip');
    const release = await oneSilvermereAtATime();
    try {
      await openGame(api, sm!.db);
      await sm!.start();
      await use(sm!);
    } finally {
      await sm!.stop();
      release();
    }
  },
});

/** Renames item 14 on its card, as a person would. */
async function renameHauberk(app: import('../harness/app').App) {
  const card = await app.record('Items', [14]);
  await card.set('Name', NAME);
  // Card.save, with longer to wait: four silvermeres on a four-core machine are slow to save
  await card.saveButton.click();
  await expect(app.toast(/^Saved /)).toBeVisible({ timeout: 30_000 });
  await expect(app.changes.button).toHaveAccessibleName('1 change waiting to publish', { timeout: 30_000 });
}

const hauberk = (sm: Silvermere) => sm.row('SELECT name FROM items WHERE number = ?', 14)?.name;

test.describe('silvermere', () => {
  // opening silvermere reads its whole world into a working copy, a publish stops and starts it,
  // and the tests take turns with silvermere (oneSilvermereAtATime)
  test.describe.configure({ timeout: 600_000 });

  test('live: an edit goes into a running silvermere, nobody disconnected', async ({ app, publish, sm, page }) => {
    await renameHauberk(app);
    const before = sm.pid();
    const player = await Telnet.connect(sm.telnetPort);
    await player.greeted();

    await publish.goto();
    await publish.keepToken(ADMIN_TOKEN);
    await expect(publish.way('Now, while it runs')).toHaveAttribute('aria-selected', 'true');
    await expect(publish.steps).toHaveText(['Check', "Hold silvermere's saves", 'Back up', 'Write the world', 'silvermere takes the new world']);
    await expect(publish.review).toContainText(NAME);

    await publish.hold();
    await publish.expectHeading('Published to silvermere', 180_000);
    for (const s of ['Check', "Hold silvermere's saves", 'Back up', 'Write the world', 'silvermere takes the new world']) await publish.expectStep(s, 'done');

    // in silvermere's database, the same silvermere still running, its hold over
    expect(hauberk(sm)).toBe(NAME);
    expect(sm.pid()).toBe(before);
    expect((await sm.call('GET', '/v1/world-hold')).json).toEqual(expect.objectContaining({ hold: null }));
    expect(fs.readdirSync(path.dirname(sm.db)).some((n) => n.startsWith('daydream-backup'))).toBe(true);
    // the player is still there and the game still answers them
    const said = player.text.length;
    player.send('');
    await expect.poll(() => player.text.length).toBeGreaterThan(said);
    expect(player.closed).toBe(false);
    player.close();

    await publish.close();
    await app.changes.expectCount(0);
    await expect(publish.last).toContainText('it went through', { timeout: 30_000 });
    // with nothing left to publish, the page still leads with the live way
    await expect(publish.way('Now, while it runs')).toHaveAttribute('aria-selected', 'true');
  });

  test('now: silvermere warns, stops, is written and started again', async ({ app, publish, sm }) => {
    await renameHauberk(app);
    const before = sm.pid();
    const player = await Telnet.connect(sm.telnetPort);
    await player.greeted();

    await publish.goto();
    await publish.keepToken(ADMIN_TOKEN);
    await publish.autostart(true);
    await publish.choose('Now, with silvermere stopped');
    await expect(publish.steps).toHaveText(['Check', 'Warn the players', 'Shut down', 'Back up', 'Write the world', 'Start silvermere again']);
    await publish.closesIn('Now');

    await publish.hold();
    await publish.expectHeading('Published to silvermere', 180_000);
    for (const s of ['Check', 'Shut down', 'Back up', 'Write the world', 'Start silvermere again']) await publish.expectStep(s, 'done');

    // the telnet player went with the old silvermere; a new one runs on the new world
    await expect.poll(() => player.closed).toBe(true);
    expect(hauberk(sm)).toBe(NAME);
    const after = sm.pid();
    expect(after).toBeTruthy();
    expect(after).not.toBe(before);
    expect(await sm.answers()).toBe(true);
    const again = await Telnet.connect(sm.telnetPort);
    await again.greeted();
    again.close();
    await app.changes.expectCount(0);
  });

  test('now: a shopkeeper already in play takes his new name', async ({ app, publish, sm }) => {
    // Betram the armourer (monster 75) is in play from the start, and never dies
    const betram = () => sm.row("SELECT name, maxhp, hp FROM active_monsters WHERE knownnum = 75") as { name: string; maxhp: number; hp: number } | undefined;
    await expect.poll(() => betram()?.name, { timeout: 30_000 }).toBe('Betram');
    const card = await app.record('Monsters', [75]);
    await card.set('Name', 'Bertrand');
    await card.saveButton.click();
    await expect(app.toast(/^Saved /)).toBeVisible({ timeout: 30_000 });

    await publish.goto();
    await publish.keepToken(ADMIN_TOKEN);
    await publish.autostart(true);
    await publish.choose('Now, with silvermere stopped');
    await publish.closesIn('Now');
    await publish.hold();
    await publish.expectHeading('Published to silvermere', 180_000);
    await publish.expectStep('Start silvermere again', 'done');

    expect(sm.row('SELECT name FROM monsters WHERE number = 75')?.name).toBe('Bertrand');
    // the monster in play, as silvermere read it again when it started, and as it keeps it
    expect(betram()).toEqual(expect.objectContaining({ name: 'Bertrand' }));
    await publish.page.waitForTimeout(3000);
    expect(betram()?.name).toBe('Bertrand');
  });

  test('now, with no token: Daydream waits for the sysop to stop silvermere', async ({ app, publish, sm }) => {
    await renameHauberk(app);
    await publish.goto();
    // no token: one way only (no live one), and the sysop stops silvermere
    await expect(publish.steps).toHaveText(['Check', 'Stop silvermere', 'Back up', 'Write the world', 'Start silvermere again']);
    await expect(publish.ways).toHaveCount(0);

    await publish.hold();
    await publish.expectHeading('Waiting for silvermere to stop');
    await publish.expectStep('Stop silvermere', 'running');
    // it waits as long as silvermere runs
    await publish.page.waitForTimeout(3000);
    await publish.expectStep('Stop silvermere', 'running');
    expect(hauberk(sm)).toBe('chainmail hauberk');

    await sm.stop();
    await publish.expectHeading('Published to silvermere', 180_000);
    await publish.expectStep('Write the world', 'done');
    expect(hauberk(sm)).toBe(NAME);
    // started by hand, so it is started again only when asked to: here, it is the sysop's turn
    await publish.expectStep('Start silvermere again', /yours|skipped/.source);
    expect(sm.pid()).toBeNull();
  });

  test('Cancel while Daydream waits for the stop leaves silvermere running and the world as it was', async ({ app, publish, sm }) => {
    await renameHauberk(app);
    const before = sm.pid();
    await publish.goto();
    await publish.hold();
    await publish.expectStep('Stop silvermere', 'running');
    await publish.cancel();
    // Daydream looks at silvermere every two seconds, slower on a busy machine
    await publish.expectHeading('Publishing cancelled', 90_000);
    expect(sm.pid()).toBe(before);
    expect(await sm.answers()).toBe(true);
    expect(hauberk(sm)).toBe('chainmail hauberk');
    await publish.close();
    // the change still waits to publish
    await app.changes.expectCount(1);
  });
});

test.describe('WCC files', () => {
  test.describe.configure({ timeout: 120_000 });

  test('now: Daydream waits for the game to stop, then writes its .DAT files', async ({ app, api, publish, world }) => {
    const game = wcc(world.games);
    test.skip(!game, 'needs stock .DAT files (DAYDREAM_E2E_DATS) or the stock package');
    const host = fakeHost(game!.dir, world.dir);
    try {
      await openGame(api, game!.dir);
      await renameHauberk(app);
      await publish.goto();
      await publish.choose(/^Now, with .* stopped$/);
      await expect(publish.checks).toContainText(/running/);

      await publish.hold();
      await publish.expectHeading(/^Waiting for .* to stop…?$/);
      await publish.page.waitForTimeout(3000);
      await publish.expectStep(/^Stop /, 'running');
      expect(reread(game!.dir, 'WCCITEM', world.dir).find((r) => r.number === 14)?.name).toBe('chainmail hauberk');

      host.stop();
      await publish.expectHeading(/^Published to /, 60_000);
      for (const s of ['Check', /^Stop /, 'Back up', 'Write the changes']) await publish.expectStep(s, 'done');
      await publish.expectStep(/^Start .* again/, 'yours');
    } finally {
      host.stop();
    }
    // the files, read anew: the edit, and nothing else of the item changed
    const items = reread(game!.dir, 'WCCITEM', world.dir);
    const item = items.find((r) => r.number === 14)!;
    expect(item.name).toBe(NAME);
    expect(item.ac).toBe(180);
    expect(fs.readdirSync(game!.dir).some((n) => n.startsWith('daydream-backup'))).toBe(true);
    await publish.close();
    await app.changes.expectCount(0);
  });

  test('at the next start: only the update file is written', async ({ app, api, publish, world }) => {
    const game = wccWithUpdate(world.games);
    test.skip(!game, 'needs the stock package (its WCCUPDAT.DAT)');
    const upd = path.join(game!.dir, 'WCCUPDAT.DAT');
    const was = fs.readFileSync(upd);
    const items = fs.readdirSync(game!.dir).filter((n) => n.startsWith('WCCITEM'));
    await openGame(api, game!.dir);
    await renameHauberk(app);

    await publish.goto();
    await publish.choose('At the next start');
    await expect(publish.steps).toHaveText(['Check', 'Back up', 'Write the update file', 'Live after the next start or cleanup']);
    await publish.hold('Hold to write the update file');
    await publish.expectHeading('Update file written');
    await publish.expectStep('Write the update file', 'done');
    await publish.expectStep('Live after the next start or cleanup', 'yours');
    await expect(publish.step('Live after the next start or cleanup')).toContainText('at the next start');

    const now = fs.readFileSync(upd);
    expect(now.equals(was)).toBe(false);
    expect(now.includes(Buffer.from(NAME, 'latin1'))).toBe(true);
    // the world files are left for the game to merge into
    expect(fs.readdirSync(game!.dir).filter((n) => n.startsWith('WCCITEM'))).toEqual(items);
  });

  test('Workshop › WCC files writes the edits into a folder', async ({ app, publish, world, page }) => {
    const game = wcc(world.games, 'WGSERV');
    test.skip(!game, 'needs stock .DAT files (DAYDREAM_E2E_DATS) or the stock package');
    await renameHauberk(app);

    await app.goto('#/workshop/wcc');
    await page.getByRole('textbox', { name: 'WCC folder' }).fill(game!.dir);
    await page.getByRole('button', { name: 'Preview' }).click();
    // WCCITEMS.DAT, and the update file too when the folder has one (the stock package's does)
    const preview = page.getByText(/\d of \d+ files would change/);
    await expect(preview).toBeVisible({ timeout: 30_000 });
    const n = Number((await preview.textContent())!.match(/(\d) of/)![1]);
    expect(n === 1 || (n === 2 && fs.existsSync(path.join(game!.dir, 'WCCUPDAT.DAT'))), `${n} files would change`).toBe(true);
    await expect(page.getByText('WCCITEMS.DAT', { exact: true })).toBeVisible();
    const files = n === 1 ? '1 file' : `${n} files`;
    const write = page.locator('.run .go').getByRole('button', { name: `Write ${files}` });
    await write.hover();
    await page.mouse.down();
    await page.waitForTimeout(1500);
    await page.mouse.up();
    await expect(page.locator('#workshop').getByText(new RegExp(`^Wrote ${files} into WGSERV\\.`))).toBeVisible({ timeout: 30_000 });

    expect(reread(game!.dir, 'WCCITEM', world.dir).find((r) => r.number === 14)?.name).toBe(NAME);
    void publish;
  });
});

test.describe('MME export', () => {
  test('downloads the file MME reads, with the edit in it', async ({ app, page }) => {
    await renameHauberk(app);
    await app.goto('#/workshop/mme');
    await page.getByRole('button', { name: 'Preview' }).click();
    await expect(page.getByText(/The export would hold \d+ tables/)).toBeVisible({ timeout: 30_000 });

    const button = page.getByRole('button', { name: /^Download data-.*\.(plan|mdb)$/ });
    const [download] = await Promise.all([page.waitForEvent('download'), button.click()]);
    const name = download.suggestedFilename();
    expect(name).toMatch(/^data-v1\.11p\.(plan|mdb)$/);
    await expect(page.locator('#workshop').getByText(`Saved ${name}.`)).toBeVisible();
    if (name.endsWith('.plan')) {
      // the plan write-mdb.ps1 turns into the .mdb: tables, columns and rows, tab separated
      const plan = readPlan(fs.readFileSync((await download.path())!, 'utf8'));
      expect(Object.keys(plan)).toEqual(expect.arrayContaining(['Items', 'Monsters', 'Rooms', 'Spells', 'Shops']));
      const item = plan.Items.rows.find((r) => r.Number === 14);
      expect(item, 'item 14 is in the export').toBeTruthy();
      expect(item!.Name).toBe(NAME);
    }
  });
});
