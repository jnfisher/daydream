// docs/how-to/new-item.md: copy an item, make it a limited one, and sell it in a shop.
import { expect, test } from '../harness/fixtures';
import { bbs, openBbs, shot } from './shots';

test.use({ worldOptions: bbs });

test('make a new item', async ({ page, app, api, world }) => {
  const hide = world.dir;
  await openBbs(api);
  const hauberk = await app.record('Items', [14]);
  const copy = hauberk.root.getByRole('button', { name: 'Copy', exact: true });
  await shot(page, 'item-1-start-from', { mark: copy, hide });

  await copy.click();
  const pop = page.locator('.new-rec');
  const number = pop.getByRole('textbox', { name: 'Number' });
  await expect(number).toHaveValue(/^\d+$/);
  const n = Number(await number.inputValue());
  await shot(page, 'item-2-copy', { mark: pop.getByRole('textbox', { name: 'Number' }), hide });

  await pop.getByRole('button', { name: 'Copy', exact: true }).click();
  await expect(page).toHaveURL(new RegExp(`#/items/${n}$`));
  const item = app.card();
  await item.set('Name', 'starlit hauberk');
  await item.set('AC', 230);
  await item.set('DR', 50);
  await shot(page, 'item-3-change', { mark: [item.field('Name'), item.field('AC'), item.field('DR')], hide });

  await item.set('Game Limit', 3);
  await item.set('Cost', 25000);
  await shot(page, 'item-4-limit', { mark: [item.field('Game Limit'), item.field('Cost')], hide });
  await item.save();

  const shop = await app.record('Shops', [78]);
  await shop.set('10 Item', n);
  await shop.set('10 Max', 3);
  await shop.set('10 Normal', 1);
  await shop.set('10 Time', 240);
  await shop.set('10 Rgn#', 1);
  await shop.set('10 Rgn%', 100);
  await shot(page, 'item-5-shop', { mark: shop.field('10 Item'), hide });
  await shop.save();
  expect((await api.row('Shops', [78])).values['Item 10']).toBe(n);

  await app.record('Items', [n]);
  const where = page.getByRole('region', { name: 'Where it is in the world' });
  await expect(where).toContainText('Rhudaur Armour Shop');
  await shot(page, 'item-6-where', { mark: where, hide });

  await app.goto('#/workshop/limited');
  const find = page.getByPlaceholder('Find in the list');
  await find.fill('starlit');
  const row = page.locator('#workshop').getByText('starlit hauberk').first();
  await expect(row).toBeVisible();
  await shot(page, 'item-7-limited', { mark: find, hide });
});
