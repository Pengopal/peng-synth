import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: 'tests/e2e',
  fullyParallel: true,
  retries: process.env.CI ? 1 : 0,
  reporter: [['list']],
  // Many tests start at once against a cold server, and the engine is half a megabyte. The usual 5 seconds is too tight.
  expect: { timeout: 10_000 },
  use: { baseURL: 'http://127.0.0.1:4329', trace: 'on-first-retry' },
  // Wrangler rather than `astro preview`, because only it applies public/_headers as the live site does.
  webServer: {
    command: 'npx wrangler dev --port 4329 --ip 127.0.0.1',
    url: 'http://127.0.0.1:4329',
    reuseExistingServer: false,
    timeout: 60_000,
    env: { WRANGLER_SEND_METRICS: 'false' },
  },
  projects: [{ name: 'chrome', use: { ...devices['Desktop Chrome'], channel: 'chrome' } }],
});
