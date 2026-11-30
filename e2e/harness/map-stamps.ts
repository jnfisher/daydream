// Page helpers for the World map's stamps (StampDrawer.svelte, stamper.svelte.ts) and the
// builder's notes (NoteEditor.svelte, NotesPanel.svelte). Builds on harness/map.ts.
import { expect, type Locator, type Page } from '@playwright/test';
import type { Api } from './api';
import type { WorldMap } from './map';

export interface SavedStampRow {
  id: string;
  name: string;
  map?: number;
  room?: number;
  cells: [number, number][];
  links: { a: number; dir: number; b: number; one_way?: boolean }[];
}
export interface NoteRow {
  id: string;
  kind: 'note' | 'label' | 'region';
  text: string;
  rooms: number[];
  colour?: string;
  todo?: boolean;
  done?: boolean;
}

/** The stamps saved from the map (`.daydream/stamps.json`). */
export const savedStamps = (api: Api) => api.get<{ stamps: SavedStampRow[] }>('/api/map/stamps').then((r) => r.stamps);
/** Map `m`'s notes, from its side file. */
export const notesOf = (api: Api, m: number) =>
  api.get<{ maps: Record<string, { notes?: NoteRow[] }> }>('/api/map/pins').then((r) => r.maps[String(m)]?.notes ?? []);

/** The stamp drawer down the side of the map. */
export class StampDrawer {
  readonly root: Locator;
  constructor(
    readonly page: Page,
    readonly world: WorldMap,
  ) {
    this.root = page.locator('section.drawer[aria-label="Stamps"]');
  }
  /** Open it with S. */
  async open() {
    await this.world.keys('s');
    await expect(this.root).toBeVisible({ timeout: 15_000 });
  }
  /** A shape in it by its name (`Corridor`, `Open hall`, or a saved stamp's). */
  shape(name: string): Locator {
    return this.root.getByRole('listbox', { name: 'Shapes' }).getByRole('option').filter({ has: this.page.locator('.name', { hasText: new RegExp(`^${name}$`) }) });
  }
  /** Hold a shape (a shape held already stays held: clicking it again would put it away). */
  async pick(name: string) {
    if ((await this.shape(name).getAttribute('aria-selected')) !== 'true') await this.shape(name).click();
    await expect(this.shape(name)).toHaveAttribute('aria-selected', 'true');
  }
  /** What the held stamp would do where it is aimed (`Here: 5 rooms 30/2–6 · 8 exits.`). */
  get said(): Locator {
    return this.root.locator('p.said');
  }
  /** Put the held stamp down with its first cell at cell (x, y): the pointer goes there, then clicks. */
  async putAt(x: number, y: number) {
    const p = await this.world.cellAt(x, y);
    await this.page.mouse.move(p.x - 30, p.y - 30);
    await this.page.mouse.move(p.x, p.y, { steps: 4 });
    await expect(this.said).toContainText('Here:');
    await this.page.mouse.click(p.x, p.y);
  }
}

/** The note editor that opens on the map (N, Shift+N, or a note clicked). */
export class NoteEditor {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('.note-edit[role=dialog]');
  }
  get text(): Locator {
    return this.root.locator('textarea[aria-label="The note"], input[aria-label="The label"], input[aria-label="The region\'s name"]').first();
  }
  checkbox(name: 'A thing to do' | 'Done'): Locator {
    return this.root.getByRole('checkbox', { name });
  }
  /** Add (a new one) or Done (one changed). */
  async keep() {
    await this.root.getByRole('button', { name: /^(Add|Done)$/ }).click();
    await expect(this.root).toBeHidden();
  }
  async remove() {
    await this.root.getByRole('button', { name: 'Delete' }).click();
    await expect(this.root).toBeHidden();
  }
}

/** The Notes menu in the map's top bar. */
export class NotesMenu {
  readonly button: Locator;
  readonly pop: Locator;
  constructor(readonly page: Page) {
    this.button = page.getByRole('button', { name: /^Notes on the map/ });
    this.pop = page.locator('.notes-pop');
  }
  async open() {
    if (!(await this.pop.isVisible())) await this.button.click();
    await expect(this.pop).toBeVisible();
  }
  /** The list's rows, one per note shown. */
  get rows(): Locator {
    return this.pop.locator('ul.list > li');
  }
  /** Show To do or All. */
  async show(which: 'To do' | 'All') {
    await this.pop.getByRole('radiogroup', { name: 'Which notes' }).getByRole('radio', { name: new RegExp(`^${which}`) }).click();
  }
  done(text: string): Locator {
    return this.pop.getByRole('checkbox', { name: `Done: ${text}` });
  }
}
