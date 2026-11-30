// The test fixtures: import { test, expect } from '../harness/fixtures' in every test.
//
//   world  a fresh stock world served by the real binary, for this test alone
//   api    that server's JSON API (harness/api.ts), to set up and read back
//   app    page helpers (harness/app.ts); `page` already points at the world (baseURL)
//
// Per file or describe: test.use({ worldOptions: { prepare, args, noRealm } }).
import { test as base, expect } from '@playwright/test';
import { Api } from './api';
import { App } from './app';
import { startWorld, type World, type WorldOptions } from './world';

interface Fixtures {
  worldOptions: WorldOptions;
  /** Fail the test on an uncaught error in the page (default true). */
  failOnPageError: boolean;
  world: World;
  api: Api;
  app: App;
}

export const test = base.extend<Fixtures>({
  worldOptions: [{}, { option: true }],
  failOnPageError: [true, { option: true }],
  world: async ({ worldOptions }, use, info) => {
    const w = await startWorld(worldOptions);
    try {
      await use(w);
    } finally {
      if (info.status !== info.expectedStatus) await info.attach('server.log', { body: w.log(), contentType: 'text/plain' });
      await w.stop();
    }
  },
  baseURL: async ({ world }, use) => use(world.url),
  api: async ({ world }, use) => use(new Api(world.url)),
  page: async ({ page, failOnPageError }, use) => {
    const errors: Error[] = [];
    page.on('pageerror', (e) => errors.push(e));
    await use(page);
    if (failOnPageError && errors.length) throw new Error(`uncaught error in the page:\n${errors.map((e) => e.stack ?? e.message).join('\n\n')}`);
  },
  app: async ({ page }, use) => use(new App(page)),
});

export { expect };
export { recordHash } from './app';
export type { Cell, Key, Row, Change, Step, Game, GameListing } from './api';
