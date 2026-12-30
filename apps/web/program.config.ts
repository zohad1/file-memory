import { defineConfig } from '@playwright/test';

/** Tests with the real program and its window. Only on Windows, after `npm run build:program`. */
export default defineConfig({
  testDir: 'tests/program',
  retries: process.env.CI ? 1 : 0,
  workers: 1,
  timeout: 150_000,
  expect: { timeout: 20_000 },
});
