// Browser end-to-end tests: each test gets the real Daydream server on its own fresh copy of
// the stock 1.11p world (see harness/world.ts), so tests never see each other's edits and
// can run in parallel. How to run: e2e/README.md.
import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  globalSetup: './harness/global-setup.ts',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  // CI retries a failing test once, with a trace (a pass on the retry is reported as flaky)
  retries: process.env.CI ? 1 : 0,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  reporter: process.env.CI ? [['github'], ['list'], ['html', { open: 'never' }]] : [['list']],
  use: {
    // traces cost a lot of CPU: turn them on for a failing test with `--trace on`
    trace: process.env.CI ? 'on-first-retry' : 'off',
    screenshot: 'only-on-failure',
    viewport: { width: 1440, height: 900 },
    // the light theme, whatever the machine's setting (tests that want Starlight set it)
    colorScheme: 'light',
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } } }],
});
