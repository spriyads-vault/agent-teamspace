/** How the browser tests run. */
import { defineConfig } from '@playwright/test';

// Start the server first, as docs/development.md shows.
export default defineConfig({
  testDir: 'e2e',
  workers: 1,
  timeout: 60_000,
  use: {
    ...(process.env['CHROME'] ? { launchOptions: { executablePath: process.env['CHROME'] } } : {}),
    baseURL: process.env['TEAMSPACE_SERVER'] ?? 'http://localhost:8080', screenshot: 'only-on-failure' },
});
