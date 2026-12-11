// docs/how-to/add-monster.md: copy a monster, give it a free index in its group, and see the
// rooms that will spawn it.
import { expect, test } from '../harness/fixtures';
import { bbs, openBbs, shot } from './shots';

test.use({ worldOptions: bbs });

// the stock dire wolf: Group 5 (Mon Type 10), index 13; Darkwood Forest rooms take 1 to 5
const WOLF = 56;
// a Darkwood Forest lair on map 1 whose rooms take Group 5, index 1 to 5
const LAIR = [1, 1402];

test('add a monster', async ({ page, app, api, world }) => {
  const hide = world.dir;
  await openBbs(api);
  const wolf = await app.record('Monsters', [WOLF]);
  const copy = wolf.root.getByRole('button', { name: 'Copy', exact: true });
  await shot(page, 'monster-1-start-from', { mark: copy, hide });

  await copy.click();
  const pop = page.locator('.new-rec');
  await expect(pop.getByRole('textbox', { name: 'Number' })).toHaveValue(/^\d+$/);
  const n = Number(await pop.getByRole('textbox', { name: 'Number' }).inputValue());
  await pop.getByRole('button', { name: 'Copy', exact: true }).click();
  await expect(page).toHaveURL(new RegExp(`#/monsters/${n}$`));
  const mon = app.card();
  await mon.set('Name', 'shadow wolf');
  await mon.set('Hitpoints', 60);
  await mon.set('Experience', 90);
  await shot(page, 'monster-2-change', { mark: [mon.field('Name'), mon.field('Hitpoints'), mon.field('Experience')], hide });

  const spawns = page.getByRole('region', { name: 'Where it spawns' });
  const free = spawns.getByLabel(/^Free indexes in /);
  await expect(free).toContainText('is shared');
  await shot(page, 'monster-3-group', { mark: [mon.field('Group'), mon.field('Index')], hide });
  await shot(page, 'monster-4-shared', { mark: free, hide });

  const use = free.getByRole('button', { name: /^Use \d+$/ });
  const ix = Number((await use.textContent())!.replace(/\D/g, ''));
  expect(ix).toBeGreaterThanOrEqual(1);
  expect(ix).toBeLessThanOrEqual(5);
  await use.click();
  await expect(mon.field('Index')).toHaveValue(String(ix));
  await mon.save();
  await expect(spawns).toContainText('Darkwood Forest');
  await shot(page, 'monster-5-where', { mark: spawns, hide });

  await app.record('Rooms', LAIR);
  const here = page.getByRole('table', { name: 'What spawns here' });
  await expect(here).toContainText('shadow wolf');
  await shot(page, 'monster-6-room', { mark: here, hide });
});
