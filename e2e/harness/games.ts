// Games for the picker to find, and the Worlds page that lists them. A test puts game folders
// under `world.games` in `prepare` (a Worldgroup's WCC .DAT files, MBBSEmu's .db files, a
// silvermere install) and drives the Worlds page through `Worlds`.
//
// The files come from the stock world global setup makes: the .DAT files are written from it
// once (`daydream write-dat --out`, or DAYDREAM_E2E_DATS's own) and the silvermere database is
// exported from it once (`daydream silvermere-export`), both kept in e2e/.cache.
import { execFileSync, spawn, type ChildProcess } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { expect, type Locator, type Page } from '@playwright/test';
import { BIN, CACHE, STOCK_REALM } from './paths';

// --- the files ---------------------------------------------------------------------------

/** The stock package's unpacked .VIR files, when `daydream convert --stock` has made them. */
export function stockVirDir(): string | null {
  const root = process.env.DAYDREAM_STOCK_CACHE ?? path.join(process.env.XDG_CACHE_HOME ?? path.join(os.homedir(), '.cache'), 'daydream', 'stock');
  if (!fs.existsSync(root)) return null;
  const dir = fs.readdirSync(root).find((n) => n.startsWith('vir-') && fs.existsSync(path.join(root, n, '.complete')));
  return dir ? path.join(root, dir) : null;
}

/** Makes `dest` once with `make(tmp)`, so parallel workers never see half of it. */
function once(dest: string, make: (tmp: string) => void): string {
  if (fs.existsSync(dest)) return dest;
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  const tmp = `${dest}.tmp-${process.pid}-${crypto.randomBytes(3).toString('hex')}`;
  try {
    make(tmp);
    try {
      fs.renameSync(tmp, dest);
    } catch (e) {
      // another worker made it first
      if (!fs.existsSync(dest)) throw e;
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
  return dest;
}

/** A folder of the stock world's WCC*.DAT files (upper-case names, as a Worldgroup has them). */
export function stockDats(): string {
  const given = process.env.DAYDREAM_E2E_DATS;
  if (given) return path.resolve(given);
  return once(path.join(CACHE, 'stock-dats'), (tmp) => {
    const vir = stockVirDir();
    if (!vir) throw new Error('e2e: no stock .VIR files to write .DAT files beside: set DAYDREAM_E2E_DATS');
    fs.mkdirSync(tmp);
    execFileSync(BIN, ['write-dat', STOCK_REALM, vir, '--out', tmp], { stdio: 'pipe' });
  });
}

/** silvermere's database (SQLite) holding the stock world. */
export function stockSilvermereDb(): string {
  return once(path.join(CACHE, 'stock-silvermere.db'), (tmp) => {
    execFileSync(BIN, ['silvermere-export', STOCK_REALM, tmp], { stdio: 'pipe' });
    fs.rmSync(`${tmp}.lock`, { force: true });
  });
}

/** A Worldgroup game folder: the stock .DAT files and WGSERVER.EXE (an empty stand-in). */
export function putWorldgroup(parent: string, name = 'WGSERV'): string {
  const dir = path.join(parent, name);
  fs.cpSync(stockDats(), dir, { recursive: true });
  fs.writeFileSync(path.join(dir, 'WGSERVER.EXE'), '');
  return dir;
}

/** An MBBSEmu install: the stock world's .db files beside MBBSEmu and its appsettings.json. */
export function putMbbsemu(parent: string, name = 'MBBSEmu'): string {
  const dir = path.join(parent, name);
  fs.mkdirSync(dir, { recursive: true });
  for (const f of fs.readdirSync(STOCK_REALM)) if (f.endsWith('.db')) fs.copyFileSync(path.join(STOCK_REALM, f), path.join(dir, f));
  fs.writeFileSync(path.join(dir, 'appsettings.json'), '{}\n');
  fs.writeFileSync(path.join(dir, 'MBBSEmu'), '');
  return dir;
}

/** A silvermere install: `silvermere.toml` (the default database) and `data/silvermere.db`. */
export function putSilvermere(parent: string, name = 'silvermere'): { dir: string; db: string } {
  const dir = path.join(parent, name);
  fs.mkdirSync(path.join(dir, 'data'), { recursive: true });
  fs.writeFileSync(path.join(dir, 'silvermere.toml'), '[database]\nurl = ""   # the default\n');
  const db = path.join(dir, 'data', 'silvermere.db');
  fs.copyFileSync(stockSilvermereDb(), db);
  return { dir, db };
}

/** A file's sha256, to show a game's own files were not written. */
export function hashFile(file: string): string {
  return crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
}

/** Every file in a folder (not below it) by name, hashed. */
export function hashDir(dir: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const f of fs.readdirSync(dir).sort()) {
    const p = path.join(dir, f);
    if (fs.statSync(p).isFile()) out[f] = hashFile(p);
  }
  return out;
}

/** A process that looks like a game host (`MBBSEmu`, `WGSERVER`) running in `dir`: a
 * shell script by that name, started there. Linux and macOS only. */
export class FakeGame {
  private child: ChildProcess;
  readonly exe: string;
  constructor(dir: string, name = 'MBBSEmu') {
    // the program lives outside the game folder, so only its working folder ties it there
    const bin = fs.mkdtempSync(path.join(os.tmpdir(), 'daydream-e2e-game-'));
    this.exe = path.join(bin, name);
    // a script, not a copy of sleep: where sleep is a multi-call coreutils (Ubuntu 26.04's
    // uutils), a copy named WGSERVER is not a program it knows and exits at once. The kernel
    // names a script's process after the script; the loop leaves no long sleep behind it
    fs.writeFileSync(this.exe, '#!/bin/sh\nwhile :; do sleep 1; done\n');
    fs.chmodSync(this.exe, 0o755);
    this.child = spawn(this.exe, [], { cwd: dir, stdio: 'ignore' });
  }
  get pid() {
    return this.child.pid!;
  }
  async stop() {
    if (this.child.exitCode === null && this.child.signalCode === null) {
      const gone = new Promise((r) => this.child.once('exit', r));
      this.child.kill('SIGKILL');
      await gone;
    }
    fs.rmSync(path.dirname(this.exe), { recursive: true, force: true });
  }
}

// --- the Worlds page ---------------------------------------------------------------------

/** The Worlds page (`#/worlds`): the games found, opening one, typing one, where it looked. */
export class Worlds {
  readonly root: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('.worlds');
  }
  /** Loads the page afresh at `#/worlds` (a goto to the same hash would not ask again). */
  async goto() {
    if (/#\/worlds$/.test(this.page.url())) await this.page.reload();
    else await this.page.goto('/#/worlds');
    await this.loaded();
  }
  /** Waits for the listing: the lede no longer says it is looking. */
  async loaded() {
    await expect(this.lede).not.toHaveText(/Looking for the games/);
  }
  /** "Daydream found 3 games on this computer…" */
  get lede() {
    return this.root.locator('.hero .say p');
  }
  /** The found games' cards. */
  get cards() {
    return this.root.locator('article.wc');
  }
  /** A found game's card, by its name (`WGSERV`, `MBBSEmu`, `silvermere`, `stock`). */
  card(name: string): GameCard {
    return new GameCard(this.page, this.cards.filter({ has: this.page.locator('h3', { hasText: new RegExp(`^${escape(name)}$`) }) }));
  }
  /** The names on the cards, in order. */
  async names(): Promise<string[]> {
    return this.cards.locator('h3').allInnerTexts();
  }
  /** "Open another": the typed folder's and database's forms (absent with a token). */
  get folderInput() {
    return this.root.getByLabel('Game folder');
  }
  get databaseInput() {
    return this.root.getByLabel('silvermere’s database');
  }
  get otherCard() {
    return this.root.locator('section.card', { has: this.page.getByRole('heading', { name: 'Open another' }) });
  }
  /** Types a folder (or a database, `kind: 'silvermere'`) and opens it. */
  async openTyped(location: string, kind: 'folder' | 'silvermere' = 'folder') {
    const input = kind === 'folder' ? this.folderInput : this.databaseInput;
    await input.fill(location);
    await input.locator('xpath=..').getByRole('button').click();
  }
  /** A typed form's error under it. */
  typedError(kind: 'folder' | 'silvermere' = 'folder') {
    const input = kind === 'folder' ? this.folderInput : this.databaseInput;
    return input.locator('xpath=ancestor::form').locator('.callout.bad');
  }
  /** "Where Daydream looked": its lines. */
  get looked() {
    return this.root.locator('ul.looked > li');
  }
  async lookAgain() {
    await this.root.getByRole('button', { name: 'Look again' }).click();
    await expect(this.root.getByRole('button', { name: 'Look again' })).toBeEnabled();
  }
  /** After an open the page starts again on the game's Home. */
  async expectHome(name: string) {
    await expect(this.page).toHaveURL(/#\/home$/, { timeout: 30_000 });
    await expect(this.page.locator('.home .hero .say p')).toContainText(`You are working on ${name}`, { timeout: 30_000 });
  }
}

/** One found game's card on the Worlds page. */
export class GameCard {
  constructor(
    readonly page: Page,
    readonly root: Locator,
  ) {}
  /** Its state pill: `stopped`, `running`, `realm folder`, `checking…`. */
  get state() {
    return this.root.locator('.art .pill');
  }
  /** What it is: `Worldgroup`, `MBBSEmu, .db files`, `MajorMUD (.DAT files)`… */
  get what() {
    return this.root.locator('.meta .what');
  }
  get meta() {
    return this.root.locator('.meta');
  }
  get location() {
    return this.root.locator('.meta code');
  }
  get openNow() {
    return this.root.locator('.top .pill', { hasText: 'open now' });
  }
  get error() {
    return this.root.locator('.callout.bad');
  }
  get openButton() {
    return this.root.getByRole('button', { name: 'Open', exact: true });
  }
  get readAgainButton() {
    return this.root.getByRole('button', { name: 'Read again' });
  }
  async open() {
    await this.openButton.click();
  }
  /** Read again, and the confirm's answer: replace the copy, or keep it. */
  async readAgain(answer: 'replace' | 'keep') {
    await this.readAgainButton.click();
    const confirm = this.root.getByRole('group', { name: 'Read the game again' });
    await expect(confirm).toBeVisible();
    if (answer === 'keep') await confirm.getByRole('button', { name: 'Keep my copy' }).click();
    else await confirm.getByRole('button', { name: /^Read it again/ }).click();
  }
}

/** The open world's pill in the top bar, and its popover. */
export class WorldPill {
  readonly button: Locator;
  readonly pop: Locator;
  constructor(readonly page: Page) {
    this.button = page.locator('button.world-pill');
    this.pop = page.locator('.world-pop');
  }
  async open() {
    if (!(await this.pop.isVisible())) await this.button.click();
    await expect(this.pop).toBeVisible();
  }
  /** The popover's pills: `Running (…)`, `Stopped`, `Live files`, `2 changes waiting`. */
  get pills() {
    return this.pop.locator('.pills .pill');
  }
  async openAnother() {
    await this.open();
    await this.pop.getByRole('link', { name: /Open another world/ }).click();
  }
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
