// A world for one test: a fresh copy of the stock realm, served by the real Daydream binary on
// a free port, with its own DAYDREAM_HOME so nothing touches the machine's own games or settings.
import { spawn, type ChildProcess } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { BIN, STOCK_REALM } from './paths';

export interface WorldOptions {
  /** Change the realm's files before the server starts (add a game folder, break a record…). */
  prepare?: (w: { dir: string; realm: string; games: string; home: string }) => void | Promise<void>;
  /** Extra arguments for `daydream serve`. */
  args?: string[];
  /** Start with no realm open (the game picker's case): the realm is still copied, under `games`. */
  noRealm?: boolean;
}

export interface World {
  /** `http://127.0.0.1:<port>` */
  url: string;
  /** The test's scratch folder; everything below is thrown away after the test. */
  dir: string;
  /** The realm being served: the stock world's `.db` files. */
  realm: string;
  /** A folder `--search` looks in for games (empty unless `prepare` puts some there). */
  games: string;
  /** DAYDREAM_HOME and `--workspace`. */
  home: string;
  /** What the server has printed so far. */
  log(): string;
  stop(): Promise<void>;
  /** Stop the server and start it again on the same realm, port and home: what was saved must
   * come back from the files alone. */
  restart(): Promise<void>;
}

export async function startWorld(opts: WorldOptions = {}): Promise<World> {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'daydream-e2e-'));
  const games = path.join(dir, 'games');
  const home = path.join(dir, 'home');
  const realm = opts.noRealm ? path.join(games, 'stock') : path.join(dir, 'realm');
  fs.mkdirSync(games, { recursive: true });
  fs.mkdirSync(home, { recursive: true });
  fs.cpSync(STOCK_REALM, realm, { recursive: true });
  await opts.prepare?.({ dir, realm, games, home });

  const port = await freePort();
  const url = `http://127.0.0.1:${port}`;
  const args = ['serve', ...(opts.noRealm ? [] : [realm]), '--listen', `127.0.0.1:${port}`, '--no-default-search', '--search', games, '--workspace', home, ...(opts.args ?? [])];
  let out = '';
  let child: ChildProcess;
  let exited: number | null | undefined;
  let gone: Promise<void>;

  const launch = async () => {
    exited = undefined;
    child = spawn(BIN, args, {
      env: { ...process.env, DAYDREAM_HOME: home, DAYDREAM_TOKEN: '', RUST_LOG: process.env.RUST_LOG ?? 'warn' },
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    child.stdout!.on('data', (d) => (out += d));
    child.stderr!.on('data', (d) => (out += d));
    gone = new Promise<void>((r) => child.on('exit', (code) => ((exited = code), r())));
    const deadline = Date.now() + 30_000;
    for (;;) {
      if (exited !== undefined) throw new Error(`daydream serve exited (${exited}) before answering:\n${out}`);
      try {
        const res = await fetch(`${url}/api/health`);
        if (res.ok) return;
      } catch {
        // not listening yet
      }
      if (Date.now() > deadline) throw new Error(`daydream serve did not answer on ${url} within 30 s:\n${out}`);
      await sleep(100);
    }
  };

  const halt = async () => {
    if (exited === undefined) {
      child.kill();
      await Promise.race([gone, sleep(5000)]);
      if (exited === undefined) {
        child.kill('SIGKILL');
        await gone;
      }
    }
  };

  const stop = async () => {
    await halt();
    fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  };

  const restart = async () => {
    await halt();
    out += '\n--- restarted ---\n';
    await launch();
  };

  try {
    await launch();
  } catch (e) {
    await stop();
    throw e;
  }
  return { url, dir, realm, games, home, log: () => out, stop, restart };
}

function freePort(): Promise<number> {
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

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
