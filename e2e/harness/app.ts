// Page helpers for driving the Daydream UI. Tests should reach the UI through these, so a
// change to the markup is fixed here once. Prefer roles and accessible names; where the UI
// has none (popovers), the CSS class is named here and nowhere else.
import { expect, type Locator, type Page } from '@playwright/test';
import type { Key } from './api';

export type Place = 'Home' | 'World' | 'Library' | 'Story' | 'Players' | 'Workshop';

/** A record's link, as the UI makes it (`#/items/14`, `#/rooms/1/224`). */
export const recordHash = (table: string, key?: Key) =>
  `#/${table.toLowerCase()}${key?.length ? `/${key.map((k) => encodeURIComponent(String(k ?? ''))).join('/')}` : ''}`;

export class App {
  readonly changes: ChangesTray;
  constructor(readonly page: Page) {
    this.changes = new ChangesTray(page);
  }

  /** Load the page at `hash` (`#/items/14`, or '' for Home) and wait until a game is open. */
  async goto(hash = '', { ready = true } = {}) {
    await this.page.goto(`/${hash}`);
    if (ready) await this.ready();
  }

  /** Waits for the frame with a game open: its Changes button is up. */
  async ready() {
    await expect(this.changes.button).toBeVisible();
  }

  /** Go to a place by the rail down the left. */
  async place(name: Place) {
    await this.page.locator('a.rail-item', { hasText: name }).click();
    await expect(this.page.locator('a.rail-item[aria-current=page]', { hasText: name })).toBeVisible();
  }

  /** The toast stack's latest toast saying `text`. */
  toast(text: string | RegExp): Locator {
    return this.page.getByRole('status').locator('.toast', { hasText: text }).last();
  }

  /** Undo / redo with the keyboard, as a user would (Ctrl+Z, Ctrl+Shift+Z). */
  async undoKey() {
    await this.blur();
    await this.page.keyboard.press('ControlOrMeta+z');
  }
  async redoKey() {
    await this.blur();
    await this.page.keyboard.press('ControlOrMeta+Shift+z');
  }
  /** Take the focus out of any field, so the page's own keys (Ctrl+Z, g then a place…) apply. */
  async blur() {
    await this.page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  }

  // --- Library --------------------------------------------------------------------------

  /** Open a table in the Library (`Items`, `Monsters`, `Rooms`…), no record open. */
  async table(table: string): Promise<LibraryList> {
    await this.goto(recordHash(table));
    const list = new LibraryList(this.page);
    await expect(list.count).toHaveText(/\d/, { timeout: 30_000 });
    return list;
  }

  /** Open a record's card by its link, and wait for it. */
  async record(table: string, key: Key): Promise<Card> {
    await this.goto(recordHash(table, key));
    const card = new Card(this.page);
    // a big table (26,720 rooms) takes a while to read on a busy machine
    await expect(card.root).toBeVisible({ timeout: 30_000 });
    return card;
  }

  /** The Library's list on the page now. */
  list(): LibraryList {
    return new LibraryList(this.page);
  }

  /** The record card on the page now. */
  card(): Card {
    return new Card(this.page);
  }
}

/** The Library's list down the left: search, chips, rows, New. */
export class LibraryList {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('aside.lib-side');
  }
  get search() {
    return this.root.getByRole('searchbox');
  }
  /** "1,950 items" */
  get count() {
    return this.root.locator('.count > span').first();
  }
  /** Waits for the list's count to read `text` ("1,950 items", "3 of 1,950 items"…). */
  async expectCount(text: string | RegExp) {
    await expect(this.count).toHaveText(text);
  }
  /** The list's rows (only those scrolled into view are in the page). */
  get rows() {
    return this.root.locator('a.li');
  }
  /** The row for `name` (its title, or its number). */
  row(name: string | RegExp) {
    return this.rows.filter({ hasText: name }).first();
  }
  async find(text: string) {
    await this.search.fill(text);
  }
  /** A filter chip: All, Armour, Weapons… or Changed. */
  chip(name: string) {
    return this.root.getByRole('group', { name: 'Show only' }).getByRole('button', { name, exact: true });
  }
  /** Add a new record with New: the key it offers, or `key`'s parts typed in. Returns its card. */
  async create(key?: Key): Promise<Card> {
    await this.root.getByRole('button', { name: 'New' }).click();
    const pop = this.page.locator('.new-rec');
    await expect(pop).toBeVisible();
    if (key) {
      const inputs = pop.locator('input');
      for (const [i, part] of key.entries()) await inputs.nth(i).fill(String(part));
    }
    await pop.getByRole('button', { name: 'Add' }).click();
    await expect(this.page.getByRole('status').locator('.toast', { hasText: /^Added / }).last()).toBeVisible();
    const card = new Card(this.page);
    await expect(card.root).toBeVisible();
    return card;
  }
}

/** A record's card: its fields, Save, Discard, Copy, Delete. */
export class Card {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('article.rcard');
  }
  /** The record's name heading (`chainmail hauberk`). */
  get title() {
    return this.root.locator('h1').first();
  }
  /** "Item 14": the card's accessible name names its record. */
  async label(): Promise<string> {
    return (await this.root.getAttribute('aria-label')) ?? '';
  }
  /** A field by its label as the card shows it (`AC`, `Name`, `Worn`): a textbox or a select. */
  field(label: string): Locator {
    return this.root.locator(`input[aria-label="${label}"], select[aria-label="${label}"], textarea[aria-label="${label}"]`).first();
  }
  /** Set a field: typed into a textbox, picked by value (`'11'`) or text in a select. */
  async set(label: string, value: string | number) {
    const f = this.field(label);
    if ((await f.evaluate((e) => e.tagName)) === 'SELECT') await f.selectOption(String(value));
    else await f.fill(String(value));
  }
  async value(label: string): Promise<string> {
    return this.field(label).inputValue();
  }
  /** Switch between the Card view and All fields (NMR's tabs). */
  async view(v: 'Card' | 'All fields') {
    await this.root.getByRole('group', { name: 'Show' }).getByRole('button', { name: v, exact: true }).click();
  }
  get saveButton() {
    return this.root.getByRole('button', { name: 'Save', exact: true });
  }
  /** Save, and wait for the server's answer ("Saved item 14"). */
  async save() {
    // wait for this save's own answer: an earlier save's "Saved …" toast may still be up
    const written = this.page.waitForResponse((r) => r.request().method() === 'PUT' && /\/api\/tables\/[^/]+\/row\b/.test(r.url()));
    await this.saveButton.click();
    expect((await written).ok()).toBe(true);
    await expect(this.page.getByRole('status').locator('.toast', { hasText: /^Saved / }).last()).toBeVisible();
  }
  async discard() {
    await this.root.getByRole('button', { name: 'Discard', exact: true }).click();
  }
  /** Delete the record, through its confirm. */
  async delete() {
    await this.root.getByRole('button', { name: /^Delete / }).click();
    const pop = this.page.locator('.was-pop');
    await pop.getByRole('button', { name: 'Delete' }).click();
    await expect(this.page.getByRole('status').locator('.toast', { hasText: /^Deleted / }).last()).toBeVisible();
  }
  /** Copy the record to a new one (the key offered, or `key`). Returns the new card. */
  async copy(key?: Key): Promise<Card> {
    await this.root.getByRole('button', { name: 'Copy', exact: true }).click();
    const pop = this.page.locator('.new-rec');
    await expect(pop).toBeVisible();
    if (key) {
      const inputs = pop.locator('input');
      for (const [i, part] of key.entries()) await inputs.nth(i).fill(String(part));
    }
    await pop.locator('button[type=submit]').click();
    await expect(this.page.getByRole('status').locator('.toast', { hasText: /^Copied to / }).last()).toBeVisible();
    return new Card(this.page);
  }
}

/** The Changes button in the top bar and its tray: what waits to publish, Undo, Redo. */
export class ChangesTray {
  readonly button: Locator;
  readonly pop: Locator;
  constructor(readonly page: Page) {
    this.button = page.getByRole('button', { name: /waiting to publish$/ });
    this.pop = page.locator('.tray-pop');
  }
  /** The number on the button. */
  async count(): Promise<number> {
    const label = (await this.button.getAttribute('aria-label')) ?? '';
    return Number(label.match(/^(\d+)/)?.[1] ?? NaN);
  }
  /** Waits for the button to say `n` changes. */
  async expectCount(n: number) {
    await expect(this.button).toHaveAccessibleName(`${n} change${n === 1 ? '' : 's'} waiting to publish`);
  }
  async open() {
    if (!(await this.pop.isVisible())) await this.button.click();
    await expect(this.pop).toBeVisible();
  }
  async close() {
    if (await this.pop.isVisible()) await this.page.keyboard.press('Escape');
    await expect(this.pop).toBeHidden();
  }
  /** The tray's rows, one per changed record (`chainmail hauberk / item 14 · AC`). */
  get rows() {
    return this.pop.locator('ul.list > li');
  }
  async undo() {
    await this.open();
    await this.pop.getByRole('button', { name: 'Undo', exact: true }).click();
  }
  async redo() {
    await this.open();
    await this.pop.getByRole('button', { name: 'Redo', exact: true }).click();
  }
  /** Take one record's change back from its row. */
  async takeBack(what: string) {
    await this.open();
    await this.pop.getByRole('button', { name: `Take back ${what}` }).click();
  }
}
