// docs/how-to/classes-and-races.md: change a class and a race, and try them in Fight it.
import { expect, test } from '../harness/fixtures';
import { LabPage } from '../harness/places';
import { bbs, openBbs, shot } from './shots';

test.use({ worldOptions: bbs });

test('classes and races', async ({ page, app, api, world }) => {
  const hide = world.dir;
  await openBbs(api);
  await app.goto('#/library');
  const classes = page.getByRole('link', { name: 'Classes' }).first();
  await shot(page, 'class-1-library', { mark: classes, hide });

  const ranger = await app.record('Classes', [14]);
  await ranger.set('Combat', 4);
  await shot(page, 'class-2-change', { mark: [ranger.field('Combat'), ranger.root.getByRole('button', { name: 'Save', exact: true })], hide });
  await ranger.save();
  expect((await api.row('Classes', [14])).values['Combat']).toBe(4);

  const elf = await app.record('Races', [4]);
  await shot(page, 'race-1-card', { mark: [elf.field('Exp %'), elf.field('Hp Bonus')], hide });

  await app.goto('#/workshop/fight/1');
  const lab = new LabPage(page);
  await expect(lab.monster).toHaveText('giant rat');
  const cls = lab.field('Class');
  await cls.selectOption({ label: 'Ranger' });
  await page.waitForTimeout(800);
  await shot(page, 'class-3-fight', { mark: cls, hide });
});
