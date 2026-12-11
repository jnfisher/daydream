// A monster group's free indexes: on a monster's card (with Use, which puts the first free one
// in its Index), and in the Workshop's Monster groups list, a line for each group.
import { expect, test } from '../harness/fixtures';

test("a monster's card offers its group's first free index, and Use puts it in Index", async ({ app, api, page }) => {
  const group = Number((await api.row('Monsters', [1])).values['Group']);
  const ladder = await api.get<{ monsters: [number, string, number][] }>(`/api/spawns?group=${group}`);
  const others = ladder.monsters.filter(([n]) => n !== 1);
  expect(others.length, 'the stock giant rat has company in its group').toBeGreaterThan(0);
  const used = new Set(others.map(([, , ix]) => ix));
  let next = 1;
  while (used.has(next)) next++;
  // the rat on another monster's index: shared, so the card says so and offers a free one
  await api.save('Monsters', [1], { Index: others[0]![2] });

  const card = await app.record('Monsters', [1]);
  const free = page.getByLabel(/^Free indexes in /).first();
  await expect(free).toBeVisible({ timeout: 20_000 });
  await expect(free).toContainText(`Index ${others[0]![2]} is shared`);
  await free.getByRole('button', { name: `Use ${next}` }).click();
  await expect(card.field('Index')).toHaveValue(String(next));
  await card.save();
  expect((await api.row('Monsters', [1])).values['Index']).toBe(next);
  // its own index is free no more: the card offers the next one, or none
  await expect(free.getByRole('button', { name: `Use ${next}` })).toHaveCount(0);
});

test('the Monster groups list says each group’s free indexes', async ({ app, page }) => {
  await app.goto('#/workshop/spawns');
  const first = page.getByLabel(/^Free indexes in /).first();
  await expect(first).toBeVisible({ timeout: 20_000 });
  await expect(first).toContainText('and up');
});
