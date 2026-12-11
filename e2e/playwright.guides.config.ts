// The docs site's screenshots (docs/how-to/images): each guide in guides/ walks its steps on a
// fresh stock world, as the guide tells a reader to, and saves a picture of each. Kept apart
// from the browser tests so CI's e2e runs never take them; .github/workflows/docs-screens.yml
// runs them on demand and weekly. How to run: e2e/README.md.
import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: './guides',
  globalSetup: './harness/global-setup.ts',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  timeout: 120_000,
  expect: { timeout: 10_000 },
  reporter: [['list']],
  use: {
    trace: 'off',
    screenshot: 'only-on-failure',
    colorScheme: 'light',
  },
  projects: [{ name: 'guides', use: { ...devices['Desktop Chrome'], viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 } }],
});
