// Runs once before the tests: builds the server (unless DAYDREAM_BIN names one) and makes the
// stock world realm every test copies (kept in e2e/.cache between runs).
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { BIN, CACHE, REPO, STOCK_REALM } from './paths';

export default function globalSetup() {
  if (!process.env.DAYDREAM_BIN && !process.env.DAYDREAM_E2E_NO_BUILD) {
    console.log('e2e: cargo build -p daydream');
    execFileSync('cargo', ['build', '-p', 'daydream'], { cwd: REPO, stdio: 'inherit' });
  }
  if (!fs.existsSync(BIN)) throw new Error(`e2e: no server binary at ${BIN}: build it, or set DAYDREAM_BIN`);
  makeStockRealm();
}

/** The stock world, from DAYDREAM_E2E_DATS (a folder of stock 1.11p .DAT files) or from the
 * stock MajorMUD package (DAYDREAM_STOCK_ZIP, else the copy `daydream convert --stock` downloads
 * once and caches). Delete e2e/.cache to make it again. */
function makeStockRealm() {
  const ready = `${STOCK_REALM}.ready`;
  if (fs.existsSync(ready) && fs.existsSync(STOCK_REALM)) return;
  fs.mkdirSync(CACHE, { recursive: true });
  const tmp = `${STOCK_REALM}.tmp-${process.pid}`;
  fs.rmSync(tmp, { recursive: true, force: true });
  const dats = process.env.DAYDREAM_E2E_DATS;
  const zip = process.env.DAYDREAM_STOCK_ZIP;
  const args = dats ? ['convert', path.resolve(dats), '--realm', tmp] : zip ? ['convert', '--stock-zip', path.resolve(zip), '--realm', tmp] : ['convert', '--stock', '--realm', tmp];
  console.log(`e2e: making the stock world: daydream ${args.join(' ')}`);
  execFileSync(BIN, args, { stdio: 'inherit' });
  fs.rmSync(STOCK_REALM, { recursive: true, force: true });
  fs.renameSync(tmp, STOCK_REALM);
  fs.writeFileSync(ready, `${args.join(' ')}\n`);
}
