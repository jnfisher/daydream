// Pictures for the docs site's how-to guides (docs/how-to/images). A guide spec does each step
// as a reader would and calls `shot` with what the reader should press outlined in pink.
// Folders the test made up are shown as a reader's would be (C:\BBS\...), so the pictures
// don't carry temporary paths.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Locator, Page } from '@playwright/test';
import type { Api } from '../harness/api';
import { putWorldgroup } from '../harness/games';
import type { WorldOptions } from '../harness/world';

const HERE = path.dirname(fileURLToPath(import.meta.url));
export const IMAGES = path.resolve(HERE, '../../docs/how-to/images');

/**
 * The world the guides show: one Worldgroup BBS (`WGSERV`, the stock 1.11p .DAT files), as a
 * sysop's own computer has it. `test.use({ worldOptions: bbs })`, then `openBbs(api)` unless the
 * guide opens it from the Worlds page.
 */
export const bbs: WorldOptions = {
  noRealm: true,
  prepare: ({ games }) => {
    fs.rmSync(path.join(games, 'stock'), { recursive: true, force: true });
    putWorldgroup(games);
  },
};

/** Opens the BBS as the Worlds page's Open does. */
export async function openBbs(api: Api) {
  const g = (await api.games()).games.find((g) => g.kind === 'wcc');
  if (!g) throw new Error('no Worldgroup game found');
  await api.openGame({ id: g.id });
}

export interface ShotOptions {
  /** What to outline: the control the step says to press, or what it says to look at. */
  mark?: Locator | Locator[];
  /** Only this part of the page, with a margin around it. */
  clip?: Locator;
  /** Room around `clip`, in pixels. */
  margin?: number;
  /** Keep the toasts (hidden otherwise, so they don't cover the page). */
  toasts?: boolean;
  /** The test's own folder (`world.dir`): its games show as `C:\BBS`, its home as `C:\Daydream`. */
  hide?: string;
}

/** Saves `docs/how-to/images/<name>.png` (the guide's step) and takes the outlines off again. */
export async function shot(page: Page, name: string, o: ShotOptions = {}) {
  const marks = o.mark ? (Array.isArray(o.mark) ? o.mark : [o.mark]) : [];
  for (const m of [...marks].reverse()) await m.first().scrollIntoViewIfNeeded();
  if (!o.toasts) await page.addStyleTag({ content: '.toast { visibility: hidden !important; }' }).then((h) => h.evaluate((el) => (el as HTMLElement).setAttribute('data-dd-shot', '')));
  for (const m of marks) {
    await m.first().evaluate((el: HTMLElement) => {
      el.dataset.ddShotWas = el.getAttribute('style') ?? '';
      el.style.outline = '3px solid #ff3d9a';
      el.style.outlineOffset = '3px';
      el.style.borderRadius = el.style.borderRadius || '8px';
    });
  }
  if (o.hide) await tidyPaths(page, o.hide);
  // let the cards that read the whole world finish, transitions settle, and the pointer's hover go
  await page
    .waitForFunction(() => !/Reading the world…|Looking through the world…|Looking for the games/.test(document.body.innerText), null, { timeout: 20_000 })
    .catch(() => {});
  await page.mouse.move(0, 799);
  await page.waitForTimeout(400);
  let clip: { x: number; y: number; width: number; height: number } | undefined;
  if (o.clip) {
    const b = await o.clip.first().boundingBox();
    if (!b) throw new Error(`${name}: nothing to clip to`);
    const m = o.margin ?? 16;
    const vp = page.viewportSize()!;
    const x = Math.max(0, b.x - m);
    const y = Math.max(0, b.y - m);
    clip = { x, y, width: Math.min(vp.width - x, b.width + 2 * m), height: Math.min(vp.height - y, b.height + 2 * m) };
  }
  fs.mkdirSync(IMAGES, { recursive: true });
  await page.screenshot({ path: path.join(IMAGES, `${name}.png`), clip, caret: 'hide', animations: 'disabled' });
  await page.evaluate(() => document.querySelectorAll('style[data-dd-shot]').forEach((el) => el.remove()));
  for (const m of marks) {
    await m.first().evaluate((el: HTMLElement) => {
      const was = el.dataset.ddShotWas ?? '';
      if (was) el.setAttribute('style', was);
      else el.removeAttribute('style');
      delete el.dataset.ddShotWas;
    });
  }
}

/** Shows the test's temporary folders as an ordinary game folder would read. */
async function tidyPaths(page: Page, dir: string) {
  await page.evaluate((dir) => {
    const swaps: [string, string][] = [
      [`${dir}/games`, 'C:\\BBS'],
      [`${dir}/home`, 'C:\\Daydream'],
      [dir, 'C:\\Daydream'],
    ];
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; n = walk.nextNode()) {
      let v = n.nodeValue ?? '';
      if (!v.includes(dir)) continue;
      for (const [from, to] of swaps) v = v.split(from).join(to);
      n.nodeValue = v.replace(/(C:\\[^\s]*)/g, (p) => p.replace(/\//g, '\\'));
    }
  }, dir);
}
