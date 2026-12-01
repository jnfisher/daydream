// Publishing's helpers: real games to publish into, and the Publish page.
//
//   silvermere  a real silvermere (SILVERMERE_BIN, else the newest release under
//               ~/.cache/daydream/silvermere) on a copy of the stock world it imported itself,
//               in the test's games folder, with an admin token; read back through its SQLite
//               database, its admin API and telnet
//   wcc         a WCC game folder (the stock .DAT files of DAYDREAM_E2E_DATS, else the stock
//               package's .VIR files and WCCUPDAT.DAT), read back by converting it again
//   fakeHost    a process named like a game host (WGSERVER…) working in a folder, which
//               Daydream takes for the game running there
//   PublishPage the Publish page and the sheet that follows a publish
import { execFileSync, spawn, type ChildProcess } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { expect, type Locator, type Page } from '@playwright/test';
import type { Api, Game } from './api';
import { BIN, CACHE, STOCK_REALM } from './paths';

const require = createRequire(import.meta.url);

// ---- what the tests need from the machine -------------------------------------------------

function cacheHome(): string {
  return process.env.XDG_CACHE_HOME || path.join(os.homedir(), '.cache');
}

/** silvermere's binary: SILVERMERE_BIN, else the newest `silvermere-<version>-<target>/silvermere`
 * under ~/.cache/daydream/silvermere (where CI keeps its download); null when there is none. */
export function silvermereBin(): string | null {
  if (process.env.SILVERMERE_BIN) return fs.existsSync(process.env.SILVERMERE_BIN) ? path.resolve(process.env.SILVERMERE_BIN) : null;
  const dir = path.join(cacheHome(), 'daydream', 'silvermere');
  if (!fs.existsSync(dir)) return null;
  const found = fs
    .readdirSync(dir)
    .map((n) => ({ n, v: n.match(/^silvermere-(\d+)\.(\d+)\.(\d+)/) }))
    .filter((e) => e.v && fs.existsSync(path.join(dir, e.n, 'silvermere')))
    .sort((a, b) => {
      for (let i = 1; i <= 3; i++) if (Number(a.v![i]) !== Number(b.v![i])) return Number(b.v![i]) - Number(a.v![i]);
      return 0;
    });
  return found.length ? path.join(dir, found[0].n, 'silvermere') : null;
}

/** The stock MajorMUD package (the MBBSEmu zip): DAYDREAM_STOCK_ZIP, else the copy Daydream
 * caches (DAYDREAM_STOCK_CACHE, else ~/.cache/daydream/stock); null when there is none. */
export function stockZip(): string | null {
  const name = 'WCCMMUD_1.11p_DOS_MBBSEmu_v2.zip';
  const cands = [process.env.DAYDREAM_STOCK_ZIP, path.join(process.env.DAYDREAM_STOCK_CACHE || path.join(cacheHome(), 'daydream', 'stock'), name)];
  for (const c of cands) if (c && fs.existsSync(c)) return path.resolve(c);
  return null;
}

/** The stock package's files as Daydream unpacks them (`vir-1-<sha>`: the .VIR files and WCCUPDAT.DAT). */
function stockVirDir(): string | null {
  const dir = process.env.DAYDREAM_STOCK_CACHE || path.join(cacheHome(), 'daydream', 'stock');
  if (!fs.existsSync(dir)) return null;
  const v = fs.readdirSync(dir).find((n) => n.startsWith('vir-') && fs.existsSync(path.join(dir, n, 'WCCITEMS.VIR')));
  return v ? path.join(dir, v) : null;
}

// ---- silvermere ---------------------------------------------------------------------------

/** The admin token every test silvermere is started with (all scopes). */
export const ADMIN_TOKEN = 'daydream-e2e-admin-token';

/** silvermere's `data` folder after it imported the stock package itself (`silvermere import`),
 * made once and kept in e2e/.cache; each test copies it. */
async function silvermereSeed(bin: string, zip: string): Promise<string> {
  const version = execFileSync(bin, ['--version'], { encoding: 'utf8' }).trim().replace(/\s+/g, '-');
  const seed = path.join(CACHE, `${version}-stock`);
  const ready = `${seed}.ready`;
  if (fs.existsSync(ready)) return path.join(seed, 'data');
  fs.mkdirSync(CACHE, { recursive: true });
  const lock = `${seed}.lock`;
  // one worker makes it; the others wait for it
  for (const until = Date.now() + 120_000; ; ) {
    try {
      fs.mkdirSync(lock);
      break;
    } catch {
      if (fs.existsSync(ready)) return path.join(seed, 'data');
      if (Date.now() > until) throw new Error(`e2e: ${lock} was not let go: delete it`);
      await sleep(250);
    }
  }
  try {
    if (!fs.existsSync(ready)) {
      fs.rmSync(seed, { recursive: true, force: true });
      fs.mkdirSync(seed, { recursive: true });
      execFileSync(bin, ['import', zip], { cwd: seed, stdio: 'pipe' });
      fs.rmSync(path.join(seed, 'data', 'silvermere.db.lock'), { force: true });
      fs.writeFileSync(ready, `${version}\n`);
    }
  } finally {
    fs.rmSync(lock, { recursive: true, force: true });
  }
  return path.join(seed, 'data');
}

/** Lets one test at a time run silvermere, across the workers: a silvermere starved of CPU
 * (four of them, four browsers and four Daydreams on a small machine) answers a reload with
 * 504 "the game engine did not answer in time". Returns the release. */
export async function oneSilvermereAtATime(): Promise<() => void> {
  fs.mkdirSync(CACHE, { recursive: true });
  const lock = path.join(CACHE, 'silvermere-running.lock');
  for (;;) {
    try {
      fs.mkdirSync(lock);
      fs.writeFileSync(path.join(lock, 'pid'), String(process.pid));
      return () => fs.rmSync(lock, { recursive: true, force: true });
    } catch {
      // a lock left by a worker that died goes
      try {
        process.kill(Number(fs.readFileSync(path.join(lock, 'pid'), 'utf8')), 0);
      } catch {
        fs.rmSync(lock, { recursive: true, force: true });
      }
      await sleep(250);
    }
  }
}

export interface Silvermere {
  /** The folder silvermere runs in: silvermere.toml, data/silvermere.db. */
  dir: string;
  db: string;
  admin: string;
  telnetPort: number;
  /** Start it (`serve`, in its folder, with the admin token), and wait until it answers. */
  start(): Promise<void>;
  /** Stop whatever silvermere runs on the database, ours or the one Daydream started again. */
  stop(): Promise<void>;
  /** The pid holding the writer lock, or null when nothing does. */
  pid(): number | null;
  /** Whether /healthz answers. */
  answers(): Promise<boolean>;
  /** silvermere's admin API, with the token. */
  call(method: string, route: string, body?: unknown): Promise<{ status: number; json: any }>;
  /** A row of a table of silvermere's database, read straight from it. */
  row(sql: string, ...params: (string | number)[]): Record<string, unknown> | undefined;
  /** What silvermere has printed (ours only, not the one Daydream started again). */
  log(): string;
}

/** A silvermere game in `games/silvermere`: the stock world it imported, a silvermere.toml naming
 * free ports, not started yet. null (skip the test) without a silvermere binary or the stock zip. */
export async function silvermere(games: string): Promise<Silvermere | null> {
  const bin = silvermereBin();
  const zip = stockZip();
  if (!bin || !zip) return null;
  const seed = await silvermereSeed(bin, zip);
  const dir = path.join(games, 'silvermere');
  fs.cpSync(seed, path.join(dir, 'data'), { recursive: true });
  const [telnetPort, adminPort] = [await freePort(), await freePort()];
  fs.writeFileSync(
    path.join(dir, 'silvermere.toml'),
    `[server]\ntelnet_bind = "127.0.0.1:${telnetPort}"\nadmin_bind = "127.0.0.1:${adminPort}"\nweb_bind = ""\n`,
  );
  const db = path.join(dir, 'data', 'silvermere.db');
  const admin = `http://127.0.0.1:${adminPort}`;
  let child: ChildProcess | null = null;
  let exited = true;
  let out = '';

  const pid = () => {
    // the lock file holds the pid; the pid holds it only while it runs
    try {
      const n = Number(fs.readFileSync(`${db}.lock`, 'utf8').trim());
      if (!n) return null;
      process.kill(n, 0);
      // the lock file keeps the last holder's pid, which may be Daydream's (it takes the lock
      // to write) or a process that ended but was not waited for yet
      if (fs.existsSync(`/proc/${n}/stat`)) {
        const stat = fs.readFileSync(`/proc/${n}/stat`, 'utf8');
        if (!stat.includes('(silvermere)') || / Z /.test(stat)) return null;
      }
      return n;
    } catch {
      return null;
    }
  };
  const answers = async () => {
    try {
      return (await fetch(`${admin}/healthz`)).ok;
    } catch {
      return false;
    }
  };
  const sm: Silvermere = {
    dir,
    db,
    admin,
    telnetPort,
    async start() {
      exited = false;
      child = spawn(bin, ['serve'], { cwd: dir, env: { ...process.env, SILVERMERE_ADMIN_TOKEN: ADMIN_TOKEN }, stdio: ['ignore', 'pipe', 'pipe'] });
      child.stdout!.on('data', (d) => (out += d));
      child.stderr!.on('data', (d) => (out += d));
      child.on('exit', () => (exited = true));
      await expect.poll(answers, { timeout: 30_000, message: `silvermere did not answer:\n${out}` }).toBe(true);
    },
    async stop() {
      for (const p of [pid(), child?.pid].filter((p): p is number => !!p)) {
        try {
          process.kill(p, 'SIGTERM');
        } catch {
          // gone already
        }
      }
      // silvermere saves as it stops; give it time on a busy machine
      for (const until = Date.now() + 20_000; (pid() || (child && !exited)) && Date.now() < until; ) await sleep(100);
      for (const p of [pid(), child && !exited ? child.pid : null]) if (p) process.kill(p, 'SIGKILL');
      for (const until = Date.now() + 5_000; (pid() || (child && !exited)) && Date.now() < until; ) await sleep(100);
    },
    pid,
    answers,
    async call(method, route, body) {
      const res = await fetch(admin + route, {
        method,
        headers: { authorization: `Bearer ${ADMIN_TOKEN}`, ...(body === undefined ? {} : { 'content-type': 'application/json' }) },
        body: body === undefined ? undefined : JSON.stringify(body),
      });
      const text = await res.text();
      let json: any = text;
      try {
        json = JSON.parse(text);
      } catch {
        // not JSON
      }
      return { status: res.status, json };
    },
    row(sql, ...params) {
      const { DatabaseSync } = require('node:sqlite');
      const conn = new DatabaseSync(db, { readOnly: true });
      try {
        return conn.prepare(sql).get(...params);
      } finally {
        conn.close();
      }
    },
    log: () => out,
  };
  return sm;
}

/** A telnet connection: what it was sent, and whether it is still open. */
export class Telnet {
  private sock: net.Socket;
  text = '';
  closed = false;
  private constructor(sock: net.Socket) {
    this.sock = sock;
    sock.on('data', (d) => (this.text += d.toString('latin1')));
    sock.on('close', () => (this.closed = true));
    sock.on('error', () => (this.closed = true));
  }
  static connect(port: number): Promise<Telnet> {
    return new Promise((resolve, reject) => {
      const s = net.connect(port, '127.0.0.1', () => resolve(new Telnet(s)));
      s.once('error', reject);
    });
  }
  /** Waits until the game has said something. */
  async greeted() {
    await expect.poll(() => this.text.length, { timeout: 15_000, message: 'silvermere said nothing on telnet' }).toBeGreaterThan(0);
  }
  send(line: string) {
    this.sock.write(`${line}\r\n`);
  }
  close() {
    this.sock.destroy();
  }
}

// ---- WCC games ----------------------------------------------------------------------------

/** The WCC files the stock world (e2e/.cache/stock-realm) was made from, as global setup noted
 * them: DAYDREAM_E2E_DATS's folder, else the stock package's. */
function stockSource(): string | null {
  try {
    const args = fs.readFileSync(`${STOCK_REALM}.ready`, 'utf8').trim().split(' ');
    if (args[0] === 'convert' && !args[1].startsWith('--') && fs.existsSync(args[1])) return args[1];
  } catch {
    // not made yet: global setup makes it
  }
  return process.env.DAYDREAM_E2E_DATS ? path.resolve(process.env.DAYDREAM_E2E_DATS) : stockVirDir();
}

/** A WCC game folder `games/<name>` holding the files the stock world was made from: so its
 * records are the open world's. The stock .DAT files of DAYDREAM_E2E_DATS (no update file), or
 * the stock package's .VIR files with its WCCUPDAT.DAT. null (skip) when neither is to hand. */
export function wcc(games: string, name = 'BBS'): { dir: string; update: boolean } | null {
  const from = stockSource();
  if (!from) return null;
  const dir = path.join(games, name);
  fs.mkdirSync(dir, { recursive: true });
  for (const f of fs.readdirSync(from)) fs.copyFileSync(path.join(from, f), path.join(dir, f.toUpperCase()));
  return { dir, update: fs.readdirSync(dir).some((f) => /^WCCUPDA[T2]\.DAT$/.test(f)) };
}

/** A WCC game with the stock package's .VIR files and update file, whatever DAYDREAM_E2E_DATS says. */
export function wccWithUpdate(games: string, name = 'BBSV10'): { dir: string } | null {
  const from = stockVirDir();
  if (!from) return null;
  const dir = path.join(games, name);
  fs.mkdirSync(dir, { recursive: true });
  for (const f of fs.readdirSync(from)) fs.copyFileSync(path.join(from, f), path.join(dir, f));
  return { dir };
}

/** A game folder's records as Daydream reads them anew: the folder converted again into a
 * scratch realm (`daydream convert`), then `daydream dump` of one file, by the start of its
 * stem (`WCCITEM`: WCCITEMS on The Major BBS, WCCITEM2 on Worldgroup). */
export function reread(gameDir: string, stem: string, scratch: string): Record<string, any>[] {
  const realm = fs.mkdtempSync(path.join(scratch, 'reread-'));
  execFileSync(BIN, ['convert', gameDir, '--realm', realm], { stdio: 'pipe' });
  const file = fs.readdirSync(realm).find((n) => n.toUpperCase().startsWith(stem.toUpperCase()) && n.endsWith('.db'));
  if (!file) throw new Error(`no ${stem}* in ${gameDir}: ${fs.readdirSync(realm).join(' ')}`);
  const out = execFileSync(BIN, ['dump', realm, file.slice(0, -3)], { encoding: 'utf8', maxBuffer: 1 << 28 });
  return out
    .split('\n')
    .filter(Boolean)
    .map((l) => JSON.parse(l));
}

/** A process named like a game host (`WGSERVER`, `MBBSEmu`…) working in `dir`: Daydream sees the
 * game running there until it is stopped. A shell script by that name (as games.ts's FakeGame:
 * a copy of a multi-call `sleep`, Ubuntu 26.04's, would exit at once). */
export function fakeHost(dir: string, scratch: string, name = 'WGSERVER'): { stop(): void } {
  const bin = path.join(fs.mkdtempSync(path.join(scratch, 'host-')), name);
  fs.writeFileSync(bin, '#!/bin/sh\nwhile :; do sleep 1; done\n');
  fs.chmodSync(bin, 0o755);
  const child = spawn(bin, [], { cwd: dir, stdio: 'ignore' });
  return { stop: () => void child.kill('SIGKILL') };
}

// ---- opening a game -----------------------------------------------------------------------

/** Opens the game the picker lists at `location` (a folder, or a silvermere database file). */
export async function openGame(api: Api, location: string): Promise<Game> {
  const same = (g: Game) => path.resolve(g.location.replace(/^sqlite:(\/\/)?/, '')) === path.resolve(location);
  const listing = await api.games(true);
  const game = listing.games.find(same);
  if (!game) throw new Error(`no game at ${location}: ${JSON.stringify(listing.games)}`);
  await api.openGame({ id: game.id });
  return game;
}

// ---- the Publish page ---------------------------------------------------------------------

/** The Publish page (#/publish) and the sheet that follows a publish. */
export class PublishPage {
  readonly root: Locator;
  readonly sheet: Locator;
  constructor(readonly page: Page) {
    this.root = page.locator('.publish');
    this.sheet = page.getByRole('dialog', { name: /./ }).filter({ has: page.locator('#pub-sheet-h') });
  }
  async goto() {
    await this.page.goto('/#/publish');
    await expect(this.root.getByRole('heading', { name: 'How it gets there' })).toBeVisible({ timeout: 30_000 });
  }
  /** The ways offered, as their tabs. */
  get ways() {
    return this.root.getByRole('tablist', { name: 'Ways to publish' }).getByRole('tab');
  }
  way(title: string | RegExp) {
    return this.root.getByRole('tablist', { name: 'Ways to publish' }).getByRole('tab', { name: title });
  }
  async choose(title: string | RegExp) {
    await this.way(title).click();
    await expect(this.way(title)).toHaveAttribute('aria-selected', 'true');
  }
  /** The plan's steps for the way chosen. */
  get steps() {
    return this.root.locator('ol.steps > li h4');
  }
  /** "Last publish, just now: it went through." */
  get last() {
    return this.root.locator('.last');
  }
  /** "What goes out" */
  get review() {
    return this.root.locator('section.review');
  }
  get checks() {
    return this.root.locator('section.checks');
  }
  /** The publish button: held down until it fills. */
  button(name: string | RegExp = /^Hold to/) {
    return this.root.locator('.go').getByRole('button', { name });
  }
  /** Holds the button down until it fires, as a person must (a click does nothing). */
  async hold(name?: string | RegExp) {
    const b = this.button(name);
    // the plan reads the game again (silvermere's lock, its admin API): slow on a busy machine
    await expect(b).toBeEnabled({ timeout: 30_000 });
    await b.hover();
    await this.page.mouse.down();
    await this.page.waitForTimeout(1500);
    await this.page.mouse.up();
    // the sheet opens once the server has taken the job, which can take a while on a busy machine
    await expect(this.sheet).toBeVisible({ timeout: 30_000 });
  }
  /** "When silvermere closes": Now, 1 min… */
  async closesIn(label: string) {
    await this.root.getByRole('radiogroup', { name: 'When silvermere closes' }).getByRole('radio', { name: label }).click();
  }

  // the sheet
  get heading() {
    return this.sheet.locator('#pub-sheet-h');
  }
  /** A step of the job, by its title ("Back up", "Stop Worldgroup"…). */
  step(title: string | RegExp): Locator {
    return this.sheet.locator('ol.steps > li').filter({ has: this.page.locator('h4', { hasText: title }) });
  }
  /** Waits for a step to reach `state` (its class: waiting, running, done, yours, skipped, failed). */
  async expectStep(title: string | RegExp, state: string, timeout = 30_000) {
    await expect(this.step(title)).toHaveClass(new RegExp(`\\b${state}\\b`), { timeout });
  }
  /** The sheet's heading, which ends in … while the step it names is under way. */
  async expectHeading(text: string | RegExp, timeout = 30_000) {
    const re = typeof text === 'string' ? new RegExp(`^${text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}…?$`) : text;
    await expect(this.heading).toHaveText(re, { timeout });
  }
  /** Cancel (or Call it off) on the sheet; the server must take it (`{cancelled: true}`). */
  async cancel() {
    const answer = this.page.waitForResponse((r) => r.url().endsWith('/api/publish/cancel'));
    await this.sheet.getByRole('button', { name: /^(Cancel|Call it off)$/ }).click();
    expect(await (await answer).json()).toEqual({ cancelled: true });
  }
  async close() {
    await this.sheet.getByRole('button', { name: /^(Close|Keep it running in the background)$/ }).first().click();
    await expect(this.sheet).toBeHidden();
  }

  // the Server card (silvermere)
  get server() {
    return this.page.locator('section.server');
  }
  /** Pastes silvermere's admin token into the Server card, and keeps it. */
  async keepToken(token: string) {
    await this.server.getByRole('textbox', { name: 'Admin token' }).fill(token);
    await this.server.getByRole('button', { name: 'Keep it' }).click();
    await expect(this.server.getByRole('button', { name: 'Forget it' })).toBeVisible();
  }
  /** Turns "Start silvermere again" on or off. */
  async autostart(on: boolean) {
    const sw = this.server.getByRole('switch');
    if ((await sw.isChecked()) !== on) await sw.click();
    await expect(sw).toBeChecked({ checked: on });
  }
}

// ---- odds and ends ------------------------------------------------------------------------

export function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const s = net.createServer();
    s.unref();
    s.on('error', reject);
    s.listen(0, '127.0.0.1', () => {
      const { port } = s.address() as net.AddressInfo;
      s.close(() => resolve(port));
    });
  });
}

export const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

// ---- the MME export's plan ----------------------------------------------------------------

/** The plan write-mdb.ps1 turns into MME's .mdb, read back: each table's columns and rows
 * (`T name`, `C column type size`, `K …`, `R` values: `N`ull, `L`ong, `D`ouble, `S`text). */
export function readPlan(text: string): Record<string, { columns: string[]; rows: Record<string, string | number | null>[] }> {
  const out: ReturnType<typeof readPlan> = {};
  let t: (typeof out)[string] | null = null;
  for (const line of text.split('\n')) {
    const [kind, ...f] = line.split('\t');
    if (kind === 'T') out[f[0]] = t = { columns: [], rows: [] };
    else if (kind === 'C' && t) t.columns.push(f[0]);
    else if (kind === 'R' && t) {
      const cols = t.columns;
      t.rows.push(
        Object.fromEntries(
          f.map((v, i) => [cols[i], v[0] === 'N' ? null : v[0] === 'L' || v[0] === 'D' ? Number(v.slice(1)) : v.slice(1).replace(/\\(.)/g, (_, c) => (c === 't' ? '\t' : c === 'n' ? '\n' : c === '0' ? '\0' : c === 'r' ? '\r' : c))]),
        ),
      );
    }
  }
  return out;
}
