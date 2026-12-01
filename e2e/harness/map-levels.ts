// Helpers for the World map's levels, Walk mode, All maps and the map picker (tests/world-levels-walk.spec.ts).
import { expect, type Locator, type Page } from '@playwright/test';

/** The Show menu's Layout: Flat or In levels. */
export async function setLevels(page: Page, on: boolean) {
  await page.getByRole('button', { name: 'What the map shows' }).click();
  const seg = page.getByRole('radiogroup', { name: 'Up and down' });
  await seg.getByRole('radio', { name: on ? 'In levels' : 'Flat' }).click();
  await expect(seg.getByRole('radio', { name: on ? 'In levels' : 'Flat' })).toHaveAttribute('aria-checked', 'true');
  await page.keyboard.press('Escape');
}

/** The lift down the left of a map drawn in levels. */
export class Lift {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.getByRole('group', { name: 'Levels' });
  }
  get up() {
    return this.root.getByRole('button', { name: 'A level up' });
  }
  get down() {
    return this.root.getByRole('button', { name: 'A level down' });
  }
  /** Every level at once (pressed), or one at a time. */
  get all() {
    return this.root.getByRole('button', { name: 'Every level at once' });
  }
  /** The level button: "Level +1: pick a level". */
  get picker() {
    return this.root.getByRole('button', { name: /^Level .*: pick a level$/ });
  }
}

/** Walk mode's panel: what the pretend player reads. */
export class WalkPanel {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('section.play.walk');
  }
  get log() {
    return this.root.getByRole('log', { name: 'What the player reads' });
  }
  get close() {
    return this.root.getByRole('button', { name: 'Back to editing' });
  }
}

/** The map picker's popover: All maps, a find field, a button per map. */
export class MapPicker {
  constructor(readonly page: Page) {}
  get trigger() {
    return this.page.getByRole('button', { name: 'Pick a map' });
  }
  get pop() {
    return this.page.locator('.maps-pop');
  }
  async open() {
    await this.trigger.click();
    await expect(this.pop).toBeVisible();
  }
  get find() {
    return this.pop.getByRole('searchbox', { name: 'Find a map' });
  }
  map(m: number) {
    return this.pop.locator(`button.menu-item[title^="Map ${m}:"]`);
  }
}

/** All maps: a disc per map. */
export class AllMaps {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.getByRole('region', { name: 'All maps' });
  }
  disc(m: number) {
    return this.root.getByRole('button', { name: new RegExp(`^Map ${m}(,|$)`) });
  }
  get back() {
    return this.root.getByRole('button', { name: /^Back to map / });
  }
}
