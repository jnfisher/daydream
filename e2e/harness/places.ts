// Page helpers for the places around the Library: Home, the Ctrl+K palette, the record open
// beside the page, Compare, a card's problems, Story, the Combat lab, the theme menu, what a
// room spawns, and a field's (i).
// As in app.ts: reach the UI through these, so a change to the markup is fixed here once.
import { expect, type Locator, type Page } from '@playwright/test';

/** Home: the greeting, what waits to publish, Health, the counts, recent saves and records. */
export class HomePage {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('#home .home');
  }
  /** "You are working on stock, … Nothing is waiting to publish." */
  get sentence() {
    return this.root.locator('.hero .say > p');
  }
  /** A card of the page by its heading (`Waiting to publish`, `Recent saves`…). */
  card(heading: string): Locator {
    return this.root.locator('section.card', { has: this.page.getByRole('heading', { name: heading, exact: true }) });
  }
  /** A tile of "In this world" by what it counts (`items`, `monsters`), and its number. */
  tile(many: string): Locator {
    return this.card('In this world').locator('a.stile', { hasText: new RegExp(`^\\s*[\\d,…]+\\s*${many}\\s*$`, 'i') });
  }
  async tileCount(many: string): Promise<number> {
    const t = this.tile(many).locator('b');
    await expect(t).toHaveText(/^[\d,]+$/, { timeout: 30_000 });
    return Number((await t.innerText()).replace(/,/g, ''));
  }
  /** Health's line for a check, by the words of its title or its fine line. */
  health(text: string | RegExp): Locator {
    return this.root.locator('.health li.row', { hasText: text });
  }
}

/** The Ctrl+K palette: one box for records, commands, tools and places. */
export class Palette {
  readonly root: Locator;
  constructor(readonly page: Page) {
    // the dialog by its class: its accessible name comes and goes as the list changes
    this.root = page.locator('.palette[role=dialog]');
  }
  get input() {
    return this.root.getByRole('combobox');
  }
  /** Opens it with the keyboard, as a user would. */
  async openWithKeys() {
    await this.page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
    await this.page.keyboard.press('ControlOrMeta+k');
    await expect(this.root).toBeVisible();
  }
  /** Opens it from the top bar's search box. */
  async openFromTopBar() {
    await this.page.getByRole('button', { name: /^Search everything/ }).click();
    await expect(this.root).toBeVisible();
  }
  async type(text: string) {
    await this.input.fill(text);
  }
  /** An answer by the words it shows (`chainmail hauberk`, `Workshop`, `Theme: Starlight`). */
  option(text: string | RegExp): Locator {
    return this.root.getByRole('option').filter({ hasText: text }).first();
  }
  /** The answers under a heading (`Records`, `Commands`, `Go to`, `Workshop`). */
  group(heading: string): Locator {
    return this.root.getByRole('group', { name: heading, exact: true });
  }
  /** The answer Enter takes. */
  get selected(): Locator {
    return this.root.locator('[role=option][aria-selected=true]');
  }
}

/** The record open beside the page (Enter in the palette, a row of the Changes tray). */
export class Inspector {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('aside.inspector');
  }
  /** Its heading: the record's name. */
  get title() {
    return this.root.locator('h2').first();
  }
  async close() {
    await this.root.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(this.root).toBeHidden();
  }
}

/** What a room spawns (web/src/library/RoomSpawns.svelte): a room card's "What spawns here", and
 * the same at the top of the inspector beside the map. `scope` is the card or the inspector. */
export class RoomSpawnsView {
  readonly root: Locator;
  constructor(scope: Locator) {
    this.root = scope.locator('.rspawns');
  }
  /** The monsters it may spawn. */
  get table(): Locator {
    return this.root.getByRole('table', { name: 'What spawns here' });
  }
  get rows(): Locator {
    return this.table.locator('tbody tr');
  }
  /** A monster's row, by its name. */
  row(name: string): Locator {
    return this.rows.filter({ has: this.root.page().getByRole('button', { name, exact: true }) });
  }
  /** The chance a row shows, as a number of percent (`36%` is 36). */
  async chance(name: string): Promise<number> {
    const t = (await this.row(name).locator('td').nth(2).innerText()).trim();
    return t.startsWith('under') ? 0 : Number.parseFloat(t);
  }
}

/** A field's (i) (web/src/library/FieldHelp.svelte), by the field's label, and the note it opens. */
export class FieldHelp {
  readonly button: Locator;
  readonly pop: Locator;
  constructor(scope: Locator, label: string) {
    this.button = scope.getByRole('button', { name: `What ${label} means`, exact: true }).first();
    this.pop = scope.page().locator('.help-pop');
  }
}

/** A card's Compare sheet: the record beside the most like it, the differences marked. */
export class CompareSheet {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('.cmp-sheet');
  }
  /** Opens it from the card on the page. */
  async open() {
    await this.page.locator('article.rcard').getByRole('button', { name: 'Compare', exact: true }).click();
    await expect(this.root).toBeVisible();
    await expect(this.root.getByRole('heading', { name: 'Compare' })).toBeVisible();
  }
  /** The columns of the records it is compared with (their header cells). */
  get others(): Locator {
    return this.root.locator('thead .colh');
  }
  /** A field's row, by the label the card gives it (`AC`, `Weight`). */
  row(label: string): Locator {
    return this.root.locator('tbody tr').filter({ has: this.page.locator('th.f', { hasText: new RegExp(`^${escape(label)}$`) }) }).first();
  }
  /** The open record's value in a row. */
  mine(label: string): Locator {
    return this.row(label).locator('td.me .v');
  }
  /** The values in a row that differ from the open record's: a click copies one in. */
  diffs(label: string): Locator {
    return this.row(label).locator('button.diff');
  }
  get onlyDiffers(): Locator {
    return this.root.getByRole('checkbox', { name: 'Only what differs' });
  }
  async close() {
    await this.root.getByRole('button', { name: 'Close', exact: true }).first().click();
    await expect(this.root).toBeHidden();
  }
}

/** A card's problems: the pill by its title and the list it opens. */
export class CardProblems {
  readonly pill: Locator;
  readonly pop: Locator;
  constructor(readonly page: Page) {
    this.pill = page.locator('article.rcard .probs-pill');
    this.pop = page.locator('.probs-pop');
  }
  async open() {
    if (!(await this.pop.isVisible())) await this.pill.click();
    await expect(this.pop).toBeVisible();
  }
  /** A problem's line, by its words. */
  line(text: string | RegExp): Locator {
    return this.pop.locator('li', { hasText: text });
  }
}

/** Story: the lists of monsters that talk and rooms players type in, and a story's map. */
export class StoryPage {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('#story');
  }
  get find() {
    return this.root.getByRole('searchbox', { name: 'Find a monster or a room' });
  }
  /** `Monsters that talk` or `Rooms players type in`. */
  list(title: string): Locator {
    return this.root.getByRole('region', { name: title });
  }
  /** The list's count ("898", "3 of 898"). */
  count(title: string): Locator {
    return this.list(title).locator('header .count');
  }
  entries(title: string): Locator {
    return this.list(title).locator('li a');
  }
  /** The story open now: its heading. */
  get heading() {
    return this.root.locator('h1').first();
  }
  get play() {
    return this.root.getByRole('button', { name: 'Play it' });
  }
  /** The play panel's terminal: what the player reads. */
  get reads() {
    return this.root.getByRole('log', { name: 'What the player reads' });
  }
}

/** The Combat lab (`#/workshop/fight/<monster>`): a character against a monster. */
export class LabPage {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('#workshop .lab');
  }
  /** The monster's heading: its name, a link to its card. */
  get monster() {
    return this.root.locator('#lab-mon');
  }
  get you() {
    return this.root.getByRole('region', { name: 'Your character' });
  }
  /** A field of the character by its label (`Name`, `Level`, `Class`, `Race`). */
  field(label: string): Locator {
    return this.you.locator('label.f', { has: this.page.locator('span', { hasText: new RegExp(`^${escape(label)}$`) }) }).locator('input, select').first();
  }
  get arena() {
    return this.root.getByRole('region', { name: 'The fight' });
  }
  /** The fight's lines as the player reads them. */
  get term() {
    return this.arena.locator('.term');
  }
  /** "Won in 3 rounds" / "Lost in 9 rounds", once a fight is over. */
  get outcome() {
    return this.arena.locator('.row .pill');
  }
  hp(who: string): Locator {
    return this.arena.getByRole('meter', { name: `${who}’s hit points` });
  }
  button(name: string): Locator {
    return this.root.getByRole('button', { name, exact: true });
  }
  get odds() {
    return this.root.getByRole('region', { name: 'A thousand fights' });
  }
  /** Picks another monster through the picker beside its name. */
  async pickMonster(find: string, name: string | RegExp) {
    await this.root.locator('section.mon').getByRole('button', { name: 'Change' }).click();
    const box = this.page.getByRole('searchbox', { name: 'Find a monster' });
    await box.fill(find);
    await this.page.locator('.menu-item', { hasText: name }).first().click();
  }
}

/** The theme menu in the top bar (Theme and sounds). */
export class ThemeMenu {
  constructor(readonly page: Page) {}
  get button() {
    return this.page.getByRole('button', { name: 'Theme and sounds' });
  }
  async pick(name: 'Match my system' | 'Daydream' | 'Starlight') {
    await this.button.click();
    const group = this.page.getByRole('radiogroup', { name: 'Theme' });
    await group.getByRole('radio', { name: new RegExp(`^${name}`) }).click();
    await expect(group.getByRole('radio', { name: new RegExp(`^${name}`) })).toHaveAttribute('aria-checked', 'true');
    await this.page.keyboard.press('Escape');
  }
  /** The theme on the page: `<html data-dd>` (missing when it follows the system). */
  async applied(): Promise<string | null> {
    return this.page.evaluate(() => document.documentElement.dataset.dd ?? null);
  }
  /** What this browser remembers (`localStorage dd-theme`). */
  async stored(): Promise<string | null> {
    return this.page.evaluate(() => localStorage.getItem('dd-theme'));
  }
  /** The page's background colour as drawn, `rgb(…)`. */
  async background(): Promise<string> {
    return this.page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  }
}

/** How light a CSS `rgb(…)` colour is, 0 to 255. */
export function lightness(rgb: string): number {
  const [r = 0, g = 0, b = 0] = (rgb.match(/[\d.]+/g) ?? []).map(Number);
  return 0.299 * r + 0.587 * g + 0.114 * b;
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
