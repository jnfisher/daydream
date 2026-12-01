// A Workshop run over more records than one step keeps for undo (10,000): its button is held,
// it says Changes is the way back, and its toast offers no Undo that would fail.
import { expect, test } from '../harness/fixtures';

test('deleting every room is held, offers no Undo, and Changes puts them back', async ({ app, api, page }) => {
  await app.goto('#/workshop/delete');
  await page.getByRole('combobox', { name: 'Table' }).selectOption('Rooms');
  await page.getByText('All of them', { exact: true }).click();
  const go = page.getByRole('button', { name: 'Delete 26,720 rooms' });
  await expect(go).toBeEnabled({ timeout: 30_000 });
  await expect(page.getByText('too many for Undo')).toBeVisible();
  // a delete is held in red, not the rainbow
  await expect(go).toHaveClass(/danger/);
  await expect(go).not.toHaveClass(/rainbow/);

  // a click is not enough
  await go.click();
  await expect(page.getByText('Hold the button to go on.')).toBeVisible();
  expect((await api.rows('Rooms')).length).toBe(26_720);

  const box = (await go.boundingBox())!;
  await page.mouse.move(box.x + 20, box.y + box.height / 2);
  await page.mouse.down();
  await page.waitForTimeout(1_400);
  await page.mouse.up();
  await expect(page.getByText('Deleted 26,720 rooms. That is too many records for Undo')).toBeVisible({ timeout: 30_000 });
  await expect(page.getByRole('button', { name: 'Undo', exact: true })).toHaveCount(0);
  expect(await api.rows('Rooms')).toEqual([]);

  await api.post('/api/changes/revert', { all: true });
  expect((await api.rows('Rooms')).length).toBe(26_720);
});
