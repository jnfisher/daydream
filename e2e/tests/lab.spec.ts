// The Combat lab: a character from the world's own classes, races and items against one of its
// monsters, fought as 1.11p fights. Nothing it does writes to the world.
import { expect, test } from '../harness/fixtures';
import { LabPage } from '../harness/places';

test('a monster card’s Fight it opens the lab on that monster', async ({ app, page }) => {
  const card = await app.record('Monsters', [1]);
  await card.root.getByRole('link', { name: 'Fight it' }).click();
  await expect(page).toHaveURL(/#\/workshop\/fight\/1$/);
  const lab = new LabPage(page);
  await expect(lab.monster).toHaveText('giant rat');
  await expect(lab.root.getByText('Monster 1: 12 HP')).toBeVisible();
});

test('a fight plays round by round, then to the end, and nothing is written', async ({ app, api, page }) => {
  await app.goto('#/workshop/fight/1');
  const lab = new LabPage(page);
  await expect(lab.monster).toHaveText('giant rat');
  await lab.field('Name').fill('Tester');
  await expect(lab.hp('Tester')).toBeVisible();
  await expect(lab.hp('giant rat')).toHaveAttribute('aria-valuenow', '12');

  await lab.button('Roll a round').click();
  await expect(lab.term).toContainText('Round 1');
  // a giant rat can fall in the first round
  if (await lab.button('Fight to the end').isEnabled()) await lab.button('Fight to the end').click();
  await expect(lab.outcome).toHaveText(/(Won|Lost) in \d+ rounds?$/);
  await expect(lab.button('Roll a round')).toBeDisabled();
  // someone's hit points ran out
  const you = Number(await lab.hp('Tester').getAttribute('aria-valuenow'));
  const rat = Number(await lab.hp('giant rat').getAttribute('aria-valuenow'));
  expect(Math.min(you, rat)).toBe(0);

  await lab.button('Start over').click();
  await expect(lab.outcome).toBeHidden();
  await expect(lab.hp('giant rat')).toHaveAttribute('aria-valuenow', '12');

  expect(await api.changes()).toEqual([]);
  await app.changes.expectCount(0);
});

test('a thousand fights give the odds', async ({ app, page }) => {
  await app.goto('#/workshop/fight/1');
  const lab = new LabPage(page);
  await expect(lab.monster).toHaveText('giant rat');
  // odds are thrown away when the fight changes, as it does while the character's items are
  // still being read: run them again until they stand
  await expect(async () => {
    const run = lab.odds.getByRole('button', { name: 'Run them' });
    if (await run.isVisible()) await run.click();
    await expect(lab.odds.getByRole('button', { name: 'Again' })).toBeVisible({ timeout: 5_000 });
  }).toPass({ timeout: 40_000 });
  await expect(lab.odds).toContainText('%');
});

test('another monster and another class change the numbers', async ({ app, page }) => {
  await app.goto('#/workshop/fight/1');
  const lab = new LabPage(page);
  await expect(lab.monster).toHaveText('giant rat');
  await lab.pickMonster('lashworm', /lashworm/);
  await expect(lab.monster).toHaveText('lashworm');
  await expect(lab.root.getByText(/^Monster 2: /)).toBeVisible();
  // the link follows the monster
  await expect(page).toHaveURL(/#\/workshop\/fight\/2$/);

  const calc = lab.root.getByRole('region', { name: 'Experience to level' });
  await expect(calc).toContainText('For a Human Warrior');
  await lab.field('Class').selectOption({ label: 'Mage' });
  await lab.field('Race').selectOption({ label: 'Elf' });
  await expect(calc).toContainText('For a Elf Mage');
  // the character is kept in this browser
  await page.reload();
  await expect(lab.monster).toHaveText('lashworm');
  await expect(lab.field('Class').locator('option:checked')).toHaveText('Mage');
});

test('a level past 255 plays as 255, and the box says so once left', async ({ app, page }) => {
  await app.goto('#/workshop/fight/1');
  const lab = new LabPage(page);
  await expect(lab.monster).toHaveText('giant rat');
  const level = page.getByRole('spinbutton', { name: 'Level' });
  await level.fill('999999');
  await level.blur();
  await expect(level).toHaveValue('255');
  await expect(page.getByRole('region', { name: 'Experience to level' }).locator('tr.now td').first()).toHaveText('255');
  await expect(page.getByRole('region', { name: 'Experience to level' })).not.toContainText('-');
  // a monster's attack: what lands, then what of that you dodge
  await expect(lab.root.getByText(/lands \d+% of its blows/).first()).toBeVisible();
});
