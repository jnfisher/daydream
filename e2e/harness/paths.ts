// Where the harness finds the repository, the server binary and its cached stock world.
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const E2E_DIR = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const REPO = path.resolve(E2E_DIR, '..');
export const CACHE = path.join(E2E_DIR, '.cache');
/** The stock 1.11p world as a realm of wbtrv32 `.db` files, made once by global setup. */
export const STOCK_REALM = path.join(CACHE, 'stock-realm');
const exe = process.platform === 'win32' ? '.exe' : '';
const target = process.env.CARGO_TARGET_DIR ? path.resolve(REPO, process.env.CARGO_TARGET_DIR) : path.join(REPO, 'target');
/** The server binary: DAYDREAM_BIN, else the debug build global setup makes. */
export const BIN = process.env.DAYDREAM_BIN ? path.resolve(process.env.DAYDREAM_BIN) : path.join(target, 'debug', `daydream${exe}`);
