// Story: the lists of conversations and commands, a story's map and playing it, and the text
// they are made of (a text block's card, a message's card and how the game reads it).
import { expect, test } from '../harness/fixtures';
import { StoryPage } from '../harness/places';

test('the lists of stories, found by name, open a story', async ({ app, page }) => {
  await app.goto('#/story');
  const story = new StoryPage(page);
  await expect(story.root.getByRole('heading', { name: 'Story', level: 1 })).toBeVisible();
  const talk = 'Monsters that talk';
  await expect(story.count(talk)).toHaveText(/^[\d,]+$/, { timeout: 30_000 });
  const all = Number((await story.count(talk).innerText()).replace(/,/g, ''));
  expect(all).toBeGreaterThan(100);
  await expect(story.count('Rooms players type in')).toHaveText(/^[\d,]+$/, { timeout: 30_000 });

  await story.find.fill('old man');
  await expect(story.count(talk)).toHaveText(new RegExp(`^\\d+ of ${all.toLocaleString('en-US')}$`));
  await story.entries(talk).filter({ hasText: /^old man\s*39/ }).click();
  await expect(page).toHaveURL(/#\/story\/monsters\/39$/);
  await expect(story.heading).toHaveText('old man');
  await expect(story.root.getByText('Monster 39')).toBeVisible();
  // back to the lists, which keep the search
  await story.root.getByRole('link', { name: 'Story' }).click();
  await expect(page).toHaveURL(/#\/story$/);
  await expect(story.find).toHaveValue('old man');
});

test('playing a conversation: greet, then ask about a topic', async ({ app, page }) => {
  await app.goto('#/story/monsters/39');
  const story = new StoryPage(page);
  await expect(story.heading).toHaveText('old man');
  await story.play.click();
  await expect(story.play).toHaveAttribute('aria-pressed', 'true');
  await expect(story.reads).toContainText('Greet old man or ask about something');
  await story.root.getByRole('button', { name: 'Greet', exact: true }).click();
  await expect(story.reads).toContainText('The old man looks you over');
  await story.root.getByRole('button', { name: 'about adventurer' }).click();
  await expect(story.reads).toContainText('you newcomers');
  // a question typed as a player would: any line holding the topic's word
  await story.root.getByRole('textbox', { name: 'Ask old man about' }).fill('anything NASTY out there?');
  await story.root.getByRole('button', { name: 'Ask', exact: true }).click();
  await expect(story.reads).toContainText('With law comes chaos');
});

test('a room players type in opens as its story', async ({ app, page }) => {
  await app.goto('#/story');
  const story = new StoryPage(page);
  const rooms = story.entries('Rooms players type in');
  await expect(rooms.first()).toBeVisible({ timeout: 30_000 });
  const name = (await rooms.first().locator('b').innerText()).trim();
  await rooms.first().click();
  await expect(page).toHaveURL(/#\/story\/rooms\/\d+\/\d+$/);
  await expect(story.heading).toHaveText(name);
  await expect(story.root.getByText(/^Room \d+\/\d+$/)).toBeVisible();
});

test('a text block: what it does follows the text as it is typed, and Save keeps it', async ({ app, api, page }) => {
  const card = await app.record('Textblocks', [1, 0]);
  const does = card.root.getByRole('region', { name: 'What it does' });
  await expect(does).toContainText('Asked about adventurer shows');
  await expect(card.root.getByRole('link', { name: 'In Story' })).toHaveAttribute('href', '#/story/textblocks/1/0');

  const was = String((await api.row('Textblocks', [1, 0])).values['Data']);
  await card.root.getByRole('region', { name: 'The text' }).getByRole('button', { name: 'Edit the text' }).click();
  await card.set('Data', `${was}help:2\n`);
  await expect(does).toContainText('help shows');
  await card.save();
  expect((await api.row('Textblocks', [1, 0])).values['Data']).toBe(`${was}help:2\n`);
  await app.changes.expectCount(1);
});

test('a message: how the game reads it, with the lines as typed', async ({ app, api, page }) => {
  const card = await app.record('Messages', [975]);
  const reads = card.root.getByRole('region', { name: 'How the game reads it' });
  await expect(reads).toContainText('Used by 4 monsters');
  await expect(reads).toContainText('The unicorn impales you with its horn for 12 damage!');

  await card.root.getByRole('region', { name: 'What players see' }).getByRole('button', { name: 'Edit the text' }).click();
  await card.set('Line 1', 'The %s gores you for %d damage!');
  // the reads show the typed line before it is saved, and say it reaches them all
  await expect(reads).toContainText('The unicorn gores you for 12 damage!');
  await card.save();
  expect((await api.row('Messages', [975])).values['Line 1']).toBe('The %s gores you for %d damage!');
});

test('Story links the tables of text', async ({ app, page }) => {
  await app.goto('#/story');
  const story = new StoryPage(page);
  for (const [name, hash] of [['Text blocks', '#/textblocks'], ['Messages', '#/messages'], ['Actions', '#/actions']]) {
    await expect(story.root.locator(`a[href="${hash}"]`).first(), name).toBeVisible();
  }
  await story.root.locator('a[href="#/messages"]').first().click();
  await expect(page).toHaveURL(/#\/messages/);
  await expect(app.list().count).toHaveText('3,867 messages', { timeout: 30_000 });
});
