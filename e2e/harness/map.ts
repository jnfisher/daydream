// Page helpers for the World map (web/src/world/World.svelte). The map is drawn on a canvas, so
// where a room or a cell is comes from the canvas's `ddProbe` (set up in World.svelte's onMount)
// rather than from the page's elements; clicks and drags go to those points.
import { expect, type Locator, type Page } from '@playwright/test';
import type { Api } from './api';

export interface Point {
  x: number;
  y: number;
}
export interface Spot {
  x: number;
  y: number;
  z?: number;
}

/** What the canvas tells the tests (World.svelte). */
interface Probe {
  room(n: number): { x: number; y: number; half: number } | null;
  place(n: number): Spot | null;
  roomIn(x: number, y: number): number | null;
  cell(x: number, y: number): [number, number] | null;
  size(): number;
  level(): number;
}

/** A map room as GET /api/map sends it. */
export interface MapRoom {
  room: number;
  name: string;
  exits: { dir: number; to: number; kind: number; para1: number }[];
  light: number;
  mon_type: number;
  control: number;
  room_type: number;
  [more: string]: unknown;
}
export interface MapAnswer {
  map: number;
  maps: [number, number][];
  rooms: MapRoom[];
  pins?: Record<string, number[]>;
  levels?: boolean;
  level_pins?: Record<string, number[]>;
  notes?: { id: string; kind: string; text: string; rooms: number[]; todo?: boolean; done?: boolean }[];
}

/** Exit directions as the map numbers them. */
export const DIR = { N: 0, S: 1, E: 2, W: 3, NE: 4, NW: 5, SE: 6, SW: 7, U: 8, D: 9 } as const;
/** The key that goes each way (the arrow keys, and the number pad's corners). */
export const DIR_KEY: Record<number, string> = { 0: 'ArrowUp', 1: 'ArrowDown', 2: 'ArrowRight', 3: 'ArrowLeft', 4: 'Numpad9', 5: 'Numpad7', 6: 'Numpad3', 7: 'Numpad1', 8: 'u', 9: 'd' };
/** The way back of each direction. */
export const OPPOSITE: Record<number, number> = { 0: 1, 1: 0, 2: 3, 3: 2, 4: 7, 7: 4, 5: 6, 6: 5, 8: 9, 9: 8 };

/** The map's API: one map's rooms, places and notes. */
export class MapApi {
  constructor(readonly api: Api) {}
  map = (m: number) => this.api.get<MapAnswer>(`/api/map?map=${m}`);
  async room(m: number, n: number): Promise<MapRoom | undefined> {
    return (await this.map(m)).rooms.find((r) => r.room === n);
  }
  /** Where room `n` leads `dir` (0 when it has no exit that way), from its Rooms record. */
  async exit(m: number, n: number, dir: number): Promise<number> {
    const v = await this.api.rowIfAny('Rooms', [m, n]);
    return Number(v?.[`Exit ${dir}`] ?? 0);
  }
  /**
   * Makes rooms on map `m` through the API (a map no stock room uses, such as 30, starts empty,
   * so every cell around them is free): each with its name and plain exits `{ [dir]: to }`.
   */
  async seed(m: number, rooms: { room: number; name?: string; exits?: Record<number, number>; values?: Record<string, string | number> }[]) {
    for (const r of rooms) {
      const values: Record<string, string | number> = { 'Map Number': m, 'Room Number': r.room, Name: r.name ?? `Room ${r.room}`, ...r.values };
      for (const [d, to] of Object.entries(r.exits ?? {})) values[`Exit ${d}`] = to;
      await this.api.insert('Rooms', values);
    }
  }
  /** The map's side file (pins, levels, notes), as exported. */
  file = () => this.api.get<{ maps: Record<string, { pins: Record<string, number[]>; levels?: boolean; level_pins?: Record<string, number[]>; notes?: MapAnswer['notes'] }> }>('/api/map/pins');
  /** The highest room number on a map. */
  async top(m: number): Promise<number> {
    return Math.max(...(await this.map(m)).rooms.map((r) => r.room));
  }
}

/** The World map: its canvas, its tools along the top, its keys. */
export class WorldMap {
  readonly canvas: Locator;
  constructor(readonly page: Page) {
    this.canvas = page.locator('canvas.map');
  }

  /** Open map `m` (and select room `n`), and wait until it is drawn. */
  async open(m: number, n?: number) {
    await this.page.goto(`/#/world/${m}${n === undefined ? '' : `/${n}`}`);
    await expect(this.canvas).toBeVisible({ timeout: 30_000 });
    await expect(this.canvas).toHaveAttribute('aria-label', new RegExp(`^Map ${m} of`), { timeout: 30_000 });
    await expect.poll(() => this.probe((p, r) => !!p.room(r), n ?? 1), { timeout: 30_000 }).toBe(true);
    if (n !== undefined) await this.expectSelected(n);
  }

  private probe<T, A>(fn: (p: Probe, a: A) => T, arg: A): Promise<T> {
    return this.canvas.evaluate(
      (c, [src, a]) => {
        const p = (c as unknown as { ddProbe: Probe }).ddProbe;
        return new Function('p', 'a', `return (${src})(p, a)`)(p, a) as T;
      },
      [fn.toString(), arg] as const,
    );
  }

  /**
   * Waits until the map holds still: the canvas's place and size and the camera unchanged for a
   * few frames. A panel opening beside the map, the card, or a camera move after a read all move
   * the rooms a moment later, and on a busy machine that moment can come after a point is read.
   */
  async settled() {
    await this.canvas.evaluate(
      (c) =>
        new Promise<void>((done) => {
          const p = (c as unknown as { ddProbe: Probe }).ddProbe;
          const look = () => {
            const b = c.getBoundingClientRect();
            const o = p.cell(0, 0);
            return [b.x, b.y, b.width, b.height, o?.[0], o?.[1], p.size()].join();
          };
          let last = look();
          let same = 0;
          const end = performance.now() + 5000;
          const tick = () => {
            const now = look();
            same = now === last ? same + 1 : 0;
            last = now;
            if (same >= 3 || performance.now() > end) done();
            else requestAnimationFrame(tick);
          };
          requestAnimationFrame(tick);
        }),
    );
  }

  /** Where room `n` is drawn, on the page (null when not on the map). */
  async roomAt(n: number): Promise<(Point & { half: number }) | null> {
    await this.settled();
    const r = await this.probe((p, a) => p.room(a), n);
    if (!r) return null;
    const box = (await this.canvas.boundingBox())!;
    return { x: box.x + r.x, y: box.y + r.y, half: r.half };
  }
  /** The middle of cell (x, y), on the page. */
  async cellAt(x: number, y: number): Promise<Point> {
    await this.settled();
    const c = await this.probe((p, a) => p.cell(a[0], a[1]), [x, y] as [number, number]);
    const box = (await this.canvas.boundingBox())!;
    return { x: box.x + c![0], y: box.y + c![1] };
  }
  /** The cell room `n` is drawn in. */
  place(n: number): Promise<Spot | null> {
    return this.probe((p, a) => p.place(a), n);
  }
  /** The room drawn in cell (x, y) on the level shown, or null. */
  roomIn(x: number, y: number): Promise<number | null> {
    return this.probe((p, a) => p.roomIn(a[0], a[1]), [x, y] as [number, number]);
  }
  /** A way out of room `n` with no exit and a free cell that way, for a dig (the first of `dirs`). */
  async freeWay(n: number, exits: number[], dirs = [0, 1, 2, 3]): Promise<number | null> {
    const p = await this.place(n);
    if (!p) return null;
    const STEP: Record<number, [number, number]> = { 0: [0, -1], 1: [0, 1], 2: [1, 0], 3: [-1, 0], 4: [1, -1], 5: [-1, -1], 6: [1, 1], 7: [-1, 1] };
    for (const d of dirs) {
      if (exits.includes(d)) continue;
      const [dx, dy] = STEP[d]!;
      if ((await this.roomIn(p.x + dx, p.y + dy)) === null) return d;
    }
    return null;
  }
  /** A cell's width on screen. */
  cellSize(): Promise<number> {
    return this.probe((p) => p.size(), 0);
  }
  /** The level shown (0 when the map is flat). */
  level(): Promise<number> {
    return this.probe((p) => p.level(), 0);
  }

  /** The room selected, from the address (`#/world/1/224`). */
  selected(): number | null {
    const m = this.page.url().match(/#\/world\/\d+\/(\d+)/);
    return m ? Number(m[1]) : null;
  }
  async expectSelected(n: number) {
    await expect.poll(() => this.selected(), { timeout: 15_000 }).toBe(n);
  }

  /** Click room `n` on the canvas. */
  async click(n: number, opts: { modifiers?: ('Shift' | 'Alt' | 'Control')[] } = {}) {
    const p = await this.roomAt(n);
    if (!p) throw new Error(`room ${n} is not drawn`);
    // mouse.click ignores modifier keys: hold them down around the click
    for (const k of opts.modifiers ?? []) await this.page.keyboard.down(k);
    await this.page.mouse.click(p.x, p.y);
    for (const k of opts.modifiers ?? []) await this.page.keyboard.up(k);
  }

  /** A press, a move in steps through `points`, and a release. */
  async drag(points: Point[], steps = 6) {
    const m = this.page.mouse;
    await m.move(points[0]!.x, points[0]!.y);
    await m.down();
    for (const p of points.slice(1)) await m.move(p.x, p.y, { steps });
    await m.up();
  }

  /** Press keys with the map's focus (the canvas), as a builder would. */
  async keys(...keys: string[]) {
    // take the focus out of any field, so the map's own keys apply
    await this.page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
    for (const k of keys) await this.page.keyboard.press(k);
  }
  /** Go `dir` (DIR.N…) with its key, `count` times as typed digits first when more than one. */
  async go(dir: number, count = 1) {
    const ks = count > 1 ? [...String(count)] : [];
    await this.keys(...ks, DIR_KEY[dir]!);
  }

  /** The tools along the top. */
  get buildButton() {
    return this.page.getByRole('button', { name: /^(Build|Done)/ }).first();
  }
  async building(): Promise<boolean> {
    return ((await this.page.locator('button[title^="Done building"]').count()) ?? 0) > 0;
  }
  /** Build mode on or off (B). */
  async setBuilding(on: boolean) {
    if ((await this.building()) !== on) await this.keys('b');
    await expect.poll(() => this.building()).toBe(on);
  }

  /** The latest toast saying `text`. */
  toast(text: string | RegExp): Locator {
    return this.page.getByRole('status').locator('.toast', { hasText: text }).last();
  }
  /** Waits for the toast an edit's save shows (`Dug room 1/…`). */
  async saved(text: string | RegExp) {
    await expect(this.toast(text)).toBeVisible({ timeout: 15_000 });
  }

  /** The card beside the map (`ROOM 1/1`, Town Gates). */
  get inspector(): Locator {
    return this.page.locator('#dd-inspector');
  }

  /** The name field Enter opens on the selected room in Build mode. */
  nameField(m: number, n: number): Locator {
    return this.page.getByRole('textbox', { name: `Room ${m}/${n}'s name` });
  }
}
