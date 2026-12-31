/** How the web app is built, and where it finds the server while you develop. */
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

const server = process.env['TEAMSPACE_SERVER'] ?? 'http://localhost:8080';

export default defineConfig({
  plugins: [react()],
  // Small files stay files, because our security rules refuse built-in data.
  build: { assetsInlineLimit: 0 },
  server: { proxy: { '/api': server } },
  test: { include: ['src/**/*.test.ts'] },
});
