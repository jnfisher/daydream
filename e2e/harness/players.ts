// The Players place: its overview (players/Roster.svelte), a user's ⋯ menu of NMR's user tools
// (players/UserTools.svelte), and a few invented players to test with. The stock world has no
// users, gangs or bank books, so tests add them through the API (never real sysop data).
import { expect, type Locator, type Page } from '@playwright/test';
import type { Api, Cell } from './api';
import type { App, Card } from './app';

export type Values = Record<string, Cell>;

/** Three users, a gang two of them name, and two bank books of Ann's. */
export const ANN: Values = {
  'BBS Name': 'Ann', 'First Name': 'Annabel', 'Last Name': 'Stone', Race: 1, Class: 1, Level: 30, Lives: 9,
  'Max HP': 300, HP: 10, 'Max Mana': 0, Gold: 5, Gang: 'reds', 'Map Number': 1, 'Room Number': 1,
};
export const BOB: Values = {
  'BBS Name': 'Bob', 'First Name': 'Bobo', Race: 5, Class: 12, Level: 12, Lives: 0,
  'Max HP': 80, HP: 0, 'Max Mana': 40, Mana: 3, Gang: 'reds', 'Map Number': 1, 'Room Number': 2,
  'Trail 1 Map': 1, 'Trail 1 Room': 1, 'Spell Cast 0': 14, 'Spell Cast 0 Value': 5, 'Spell Cast 0 Rounds': 9,
};
export const CID: Values = {
  'BBS Name': 'Cid', 'First Name': 'Cidric', Race: 2, Class: 4, Level: 5, Lives: 3, 'Max HP': 40, HP: 40, Runic: 1,
  'Map Number': 1, 'Room Number': 1,
};
export const REDS: Values = { KeyName: 'reds', 'Display Name': 'The Reds', Leader: 'Ann', Members: 1 };
/** Shop 8 is the Bank of Godfrey, 83 the Rhudaur Bank. */
export const BOOKS: Values[] = [
  { 'BBS Name': 'Ann', 'Shop #': 8, Amount: 12345, Loan: 0 },
  { 'BBS Name': 'Ann', 'Shop #': 83, Amount: 100, Loan: 50 },
];

/** Puts the invented players into the world (6 records, so 6 changes waiting). */
export async function seedPlayers(api: Api) {
  for (const u of [ANN, BOB, CID]) await api.insert('Users', u);
  await api.insert('Gangs', REDS);
  for (const b of BOOKS) await api.insert('BankBooks', b);
}

/** NMR's user tools, by the ⋯ menu's labels. */
export type UserTool =
  | 'Revive…'
  | 'Paste stats…'
  | 'Paste inventory…'
  | 'Paste spellbook…'
  | 'Import a character…'
  | 'Export the character'
  | 'Copy to another BBS name…';

export class Players {
  constructor(readonly app: App) {}
  get page(): Page {
    return this.app.page;
  }

  /** The overview: `#/players` with no user open. */
  async open(): Promise<Roster> {
    // `#/players` goes back to the table last left; the overview is the Users list with no user open
    await this.app.goto('#/users');
    const r = new Roster(this.page);
    await expect(r.root).toBeVisible();
    return r;
  }

  /** The Users / Gangs / Bank books switch above the list. */
  tableTab(name: 'Users' | 'Gangs' | 'Bank books'): Locator {
    return this.page.getByRole('navigation', { name: 'Tables' }).getByRole('link', { name, exact: true });
  }

  /** Opens one of a user's tools from their card's ⋯ menu; answers its dialog. */
  async tool(card: Card, name: UserTool): Promise<ToolDialog> {
    await card.root.getByRole('button', { name: /^More for / }).click();
    await this.page.locator('.more-pop').getByRole('button', { name: new RegExp(`^${name.replace(/[.…]/g, '\\$&')}`) }).click();
    const d = new ToolDialog(this.page);
    await expect(d.root).toBeVisible();
    return d;
  }
}

/** Players, at a glance. */
export class Roster {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('.roster');
  }
  /** The sentence under "Players": how many users, gangs and bank books. */
  get says(): Locator {
    return this.root.locator('.hero .say p').first();
  }
  /** A board's card by its heading (`Highest levels`, `Gangs`, `Carrying the most coin`). */
  section(heading: string): Locator {
    return this.root.locator('section.card').filter({ has: this.page.locator('h3', { hasText: heading }) });
  }
  /** The names in Highest levels, in rank order. */
  async ranks(): Promise<string[]> {
    return this.section('Highest levels').locator('ol.ranks li a b').allInnerTexts();
  }
}

/** One of the user tools' dialogs. */
export class ToolDialog {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('.ut-sheet');
  }
  get title() {
    return this.root.locator('.ut-title');
  }
  /** The paste box (or the export's text). */
  get text() {
    return this.root.locator('textarea');
  }
  get error() {
    return this.root.getByRole('alert');
  }
  button(name: string) {
    return this.root.getByRole('button', { name, exact: true });
  }
  tick(label: string | RegExp) {
    return this.root.locator('label.tick', { hasText: label }).locator('input').first();
  }
  /** A labelled line (Copy's `BBS name`, `First name`). */
  line(label: string) {
    return this.root.locator('label.line', { hasText: label }).locator('input');
  }
  /** Pastes `text` into the box (the tool may have read the clipboard first: it is replaced). */
  async paste(text: string) {
    await this.text.fill(text);
  }
  /** NMR's "which is it?" when a name matched several records: picks `number` for `name`. */
  async choose(name: string, number: number) {
    await expect(this.root.getByText(/^More than one (item|spell) has these names/)).toBeVisible();
    await this.root.locator('.choose label', { hasText: name }).locator('select').selectOption(String(number));
  }
  async expectClosed() {
    await expect(this.root).toBeHidden();
  }
}

/** The problems pill in a card's header, and a fix from its list. */
export async function fixProblem(card: Card, fix: string) {
  await card.root.locator('.probs-pill').click();
  await card.page.locator('.probs-pop').getByRole('button', { name: fix }).click();
}
