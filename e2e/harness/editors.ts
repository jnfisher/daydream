// Page helpers for the Library's per-type editors: a card's sections, numbered slots (abilities,
// a shop's stock, who may use an item), the pick-by-name popover, a monster's attacks, a text
// block's text and what it does, and the spreadsheet grid with its column choices.
import { expect, type Locator, type Page } from '@playwright/test';
import { recordHash, type Card } from './app';

/** One group of a record card, by its heading (`Abilities`, `What it sells`). */
export class Section {
  readonly root: Locator;
  constructor(
    readonly card: Card,
    readonly title: string,
  ) {
    this.root = card.root.locator(`section.csec[aria-label="${title}"]`);
  }
  /** A field or slot cell by its label (`0 Ability`, `Attack 2 Energy`). */
  field(label: string): Locator {
    return this.root.locator(`input[aria-label="${label}"], select[aria-label="${label}"], textarea[aria-label="${label}"]`).first();
  }
  async set(label: string, value: string | number) {
    const f = this.field(label);
    if ((await f.evaluate((e) => e.tagName)) === 'SELECT') await f.selectOption(String(value));
    else await f.fill(String(value));
  }
  /** Open the next free numbered slot (the section's own Add). */
  async add() {
    await this.root.getByRole('button', { name: 'Add', exact: true }).click();
  }
  /** Clear a numbered slot by its name (`0`, `Attack 2`…). */
  async clear(slot: string) {
    await this.root.getByRole('button', { name: `Clear ${slot}`, exact: true }).click();
  }
  /** Pick by name, from the search button beside a field (`Pick an ability by name`). */
  async pickFor(label: string, find: string, choose?: string | RegExp) {
    const cell = this.field(label).locator('xpath=ancestor::span[contains(@class,"fi")][1]');
    await cell.getByRole('button', { name: /^Pick .* by name$/ }).click();
    await new Picker(this.card.page).choose(find, choose);
  }
}

/** The pick-by-name popover a field's search button (or a set's Add) opens. */
export class Picker {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('.pop.picker');
  }
  /** Type `find`, then click the first choice (or the one showing `choose`). */
  async choose(find: string, choose?: string | RegExp) {
    await expect(this.root).toBeVisible();
    await this.root.getByRole('searchbox').fill(find);
    const items = this.root.locator('button.menu-item');
    const item = choose ? items.filter({ hasText: choose }).first() : items.first();
    await item.click();
    await expect(this.root).toBeHidden();
  }
}

/** A card's section by its heading. */
export const section = (card: Card, title: string) => new Section(card, title);

/** Lines of game text (a text block's Data, a spell's description): opened to edit. */
export async function editText(s: Section) {
  const btn = s.root.getByRole('button', { name: 'Edit the text' });
  if (await btn.isVisible()) await btn.click();
}

/** A monster's attacks, as a fight plays them. */
export class Attacks {
  readonly root: Locator;
  constructor(readonly card: Card) {
    this.root = new Section(card, 'Attacks').root;
  }
  /** One attack's block (`Attack 2`). */
  attack(n: number): Locator {
    return this.root.locator(`section.atk[aria-label="Attack ${n}"]`);
  }
  field(n: number, label: string): Locator {
    return this.root.locator(`[aria-label="Attack ${n} ${label}"]`).first();
  }
  async set(n: number, label: string, value: string | number) {
    const f = this.field(n, label);
    if ((await f.evaluate((e) => e.tagName)) === 'SELECT') await f.selectOption(String(value));
    else await f.fill(String(value));
  }
  async add() {
    await this.root.getByRole('button', { name: 'Add an attack' }).click();
  }
  async clear(n: number) {
    await this.root.getByRole('button', { name: `Clear attack ${n}` }).click();
  }
  /** The legend under the odds bar: `Attack 1 70%`… */
  get legend(): Locator {
    return this.root.locator('ul.legend > li');
  }
}

/** The Library's spreadsheet grid (`#/spells?grid`). */
export class GridView {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('.grid-page');
  }
  static async open(page: Page, table: string): Promise<GridView> {
    await page.goto(`/${recordHash(table)}?grid`);
    const g = new GridView(page);
    await expect(g.root).toBeVisible({ timeout: 30_000 });
    await expect(g.rows.first()).toBeVisible({ timeout: 30_000 });
    return g;
  }
  /** "12 columns · in number order" */
  get says(): Locator {
    return this.root.locator('.gsays');
  }
  /** Column headers, as labels, after the record's number. */
  get headers(): Locator {
    return this.root.locator('thead th:not(.key)');
  }
  async headerTexts(): Promise<string[]> {
    return (await this.headers.allInnerTexts()).map((t) => t.trim());
  }
  get rows(): Locator {
    return this.root.locator('tbody tr:not(.gap)');
  }
  /** The row of a record, by its number as the grid shows it (`14`, `1/2`). */
  row(label: string): Locator {
    return this.rows.filter({ has: this.page.locator('td.key a', { hasText: new RegExp(`^${label}$`) }) }).first();
  }
  /** A cell's text, by the record's number and the column's position among the headers. */
  async cell(label: string, header: string): Promise<string> {
    const i = (await this.headerTexts()).indexOf(header);
    if (i < 0) throw new Error(`no column ${header} in the grid: ${(await this.headerTexts()).join(', ')}`);
    return (await this.row(label).locator('td').nth(i + 1).innerText()).trim();
  }
  /** Sort by a header's click (again for the other way). */
  async sortBy(header: string) {
    await this.headers.filter({ hasText: header }).first().getByRole('button').click();
  }
  /** The Columns popover. */
  get columns(): Locator {
    return this.page.locator('.pop.gcols');
  }
  async openColumns() {
    if (!(await this.columns.isVisible())) await this.root.getByRole('button', { name: 'Columns' }).click();
    await expect(this.columns).toBeVisible();
  }
  async closeColumns() {
    if (await this.columns.isVisible()) await this.page.keyboard.press('Escape');
    await expect(this.columns).toBeHidden();
  }
  /** A column's checkbox in the popover, by its label there. */
  columnBox(label: string): Locator {
    return this.columns.getByRole('checkbox', { name: label, exact: true });
  }
  /** Tick or untick a column. */
  async toggleColumn(label: string) {
    await this.openColumns();
    await this.columnBox(label).click();
  }
}
