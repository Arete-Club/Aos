import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests/ui',
  use: { channel: 'chrome', viewport: { width: 1200, height: 780 }, baseURL: 'http://127.0.0.1:1420' },
  webServer: { command: 'npm run dev', url: 'http://127.0.0.1:1420', reuseExistingServer: false },
});
