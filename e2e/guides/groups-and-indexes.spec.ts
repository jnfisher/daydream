// docs/how-to/groups-and-indexes.md: the Workshop's Monster groups list, with each group's free
// indexes.
import { expect, test } from '../harness/fixtures';
import { bbs, openBbs, shot } from './shots';

test.use({ worldOptions: bbs });

test('groups and indexes', async ({ page, app, api, world }) => {
  const hide = world.dir;
  await openBbs(api);
  await app.goto('#/workshop/spawns');
  const find = page.getByPlaceholder('Find in the list');
  await find.fill('10/');
  const free = page.getByLabel('Free indexes in Group 5');
  await expect(free).toBeVisible({ timeout: 20_000 });
  await shot(page, 'groups-1-list', { mark: [find, free], hide });

  // a monster's card: its group's ladder, every monster of the group by index
  await app.record('Monsters', [56]);
  const ladder = page.getByLabel('The monsters of Group 5 by index');
  await expect(ladder).toBeVisible();
  await shot(page, 'groups-2-ladder', { mark: page.getByRole('region', { name: 'Where it spawns' }), hide });
});
