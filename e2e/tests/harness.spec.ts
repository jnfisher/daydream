// The harness itself: each test's world is its own, and the options other suites lean on work.
import fs from 'node:fs';
import path from 'node:path';
import { expect, test } from '../harness/fixtures';

test('each test gets its own fresh world', async ({ api, world }) => {
  expect(world.realm.startsWith(world.dir)).toBe(true);
  expect(await api.changes()).toEqual([]);
  expect((await api.row('Items', [14])).values['AC']).toBe(180);
  await api.save('Items', [14], { AC: 1 });
  expect((await api.row('Items', [14])).values['AC']).toBe(1);
});

test.describe('with no game open', () => {
  test.use({ worldOptions: { noRealm: true } });

  test('the stock world is found in the games folder and opens', async ({ api, app, world }) => {
    const listing = await api.games();
    const stock = listing.games.find((g) => path.resolve(g.location) === path.resolve(world.realm));
    expect(stock, JSON.stringify(listing)).toBeTruthy();
    await api.openGame({ id: stock!.id });
    await app.goto();
    await expect(app.page.getByText('You are working on')).toBeVisible();
  });
});

test.describe('prepare', () => {
  test.use({
    worldOptions: {
      prepare: ({ games }) => fs.writeFileSync(path.join(games, 'note.txt'), 'made before the server started'),
    },
  });

  test('runs before the server starts', async ({ world }) => {
    expect(fs.readFileSync(path.join(world.games, 'note.txt'), 'utf8')).toContain('before');
  });
});
