// Helpers for the World map's Select tool (V) and Paint: its panel (web/src/world/PickBar.svelte),
// and a grid of rooms seeded on an empty map to pick from.
import { expect, type Locator, type Page } from '@playwright/test';
import { DIR, type MapApi, type Point, type WorldMap } from './map';

/**
 * Seeds a grid of `cols` × `rows` rooms on map `m`, numbered across then down from 1, each
 * joined to its neighbours east-west and north-south. `values(n)` adds Rooms fields per room.
 */
export async function seedGrid(maps: MapApi, m: number, cols: number, rows: number, values: (n: number) => Record<string, string | number> = () => ({})) {
  const at = (c: number, r: number) => r * cols + c + 1;
  const rooms = [];
  for (let r = 0; r < rows; r++)
    for (let c = 0; c < cols; c++) {
      const exits: Record<number, number> = {};
      if (c > 0) exits[DIR.W] = at(c - 1, r);
      if (c < cols - 1) exits[DIR.E] = at(c + 1, r);
      if (r > 0) exits[DIR.N] = at(c, r - 1);
      if (r < rows - 1) exits[DIR.S] = at(c, r + 1);
      const n = at(c, r);
      rooms.push({ room: n, name: `Grid ${n}`, exits, values: values(n) });
    }
  await maps.seed(m, rooms);
  return at;
}

/** The Select tool's panel beside the map. */
export class PickBar {
  readonly root: Locator;
  constructor(
    readonly page: Page,
    readonly world: WorldMap,
  ) {
    this.root = page.getByRole('region', { name: 'Select rooms' });
  }

  /** Take the tool up (V) and wait for its panel. */
  async open() {
    await this.world.keys('v');
    await expect(this.root).toBeVisible({ timeout: 15_000 });
  }

  /** Pick with: Box, Lasso, Brush, Wand or Paint. */
  async tool(name: 'Box' | 'Lasso' | 'Brush' | 'Wand' | 'Paint') {
    const b = this.root.getByRole('radiogroup', { name: 'Pick rooms with' }).getByRole('radio', { name: new RegExp(name) });
    await b.click();
    await expect(b).toHaveAttribute('aria-checked', 'true');
  }

  /** "4 rooms", "Room 30/1" or "No rooms yet". */
  get count(): Locator {
    return this.root.locator('.count b');
  }
  async expectPicked(n: number, m?: number, room?: number) {
    await expect(this.count).toHaveText(n === 0 ? 'No rooms yet' : n === 1 ? `Room ${m}/${room}` : `${n} rooms`);
  }

  /** A field's row under "Set on …" (Name, Light, Monsters, Control room, Room type). */
  setter(label: string): Locator {
    return this.root.locator('.setter').filter({ has: this.page.locator('.what', { hasText: new RegExp(`^${label}$`) }) });
  }
  /** What the picked rooms share in a field ("Mixed" when they differ). */
  shared(label: string): Locator {
    return this.setter(label).locator('.value');
  }
  /** Open a field's form, let `fill` fill it, and submit it ("Set on 4 rooms"). */
  async set(label: string, fill: (form: Locator) => Promise<void>) {
    const row = this.setter(label);
    await row.locator('button.row').click();
    const form = row.locator('form.edit');
    await expect(form).toBeVisible();
    await fill(form);
    await form.getByRole('button', { name: /^Set on / }).click();
    await expect(form).toBeHidden();
  }

  /** Paint's field: Description, Light, Monsters or Area. */
  async paintField(name: 'Description' | 'Light' | 'Monsters' | 'Area') {
    const b = this.root.getByRole('radiogroup', { name: 'Paint' }).getByRole('radio', { name });
    await b.click();
    await expect(b).toHaveAttribute('aria-checked', 'true');
  }
  /** Paint's light: one of the quick picks (`-250`), by its number. */
  async paintLight(v: number) {
    await this.root.locator('.edit.paint .chip', { hasText: new RegExp(`\\s${v}$`) }).click();
    await expect(this.root.locator('.edit.paint input.num').first()).toHaveValue(String(v));
  }
}

/** A box's corners just outside two rooms' cells (on the page), for a drag around them. */
export async function around(world: WorldMap, a: number, b: number): Promise<[Point, Point]> {
  const [pa, pb] = [await world.roomAt(a), await world.roomAt(b)];
  const s = await world.cellSize();
  const [x0, x1] = [Math.min(pa!.x, pb!.x) - s * 0.45, Math.max(pa!.x, pb!.x) + s * 0.45];
  const [y0, y1] = [Math.min(pa!.y, pb!.y) - s * 0.45, Math.max(pa!.y, pb!.y) + s * 0.45];
  return [
    { x: x0, y: y0 },
    { x: x1, y: y1 },
  ];
}
