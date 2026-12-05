import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';

// Entwicklungsmodus (DEV-001): Die Oberfläche läuft in Vite, Anfragen gehen an den
// Entwicklungsserver auf der Loopback-Adresse.
const backend = process.env.VLLM_DECK_DEV ?? 'http://127.0.0.1:8787';

export default defineConfig({
  plugins: [svelte(), svelteTesting()],
  server: {
    host: '127.0.0.1',
    port: 5173,
    proxy: {
      '/api/events': { target: backend.replace(/^http/, 'ws'), ws: true },
      '/api': backend,
    },
  },
  // DEV-002/AK2: Die Abnahmetests der Oberfläche laufen unverändert gegen beide Modi.
  // Der simulierte Dienst (src/test/backend.ts) hängt sich je Projekt an die echte
  // Transportschicht: HTTP/WebSocket bzw. Tauri-IPC. Tests nur für die Desktop-App
  // heißen *.desktop.test.ts.
  test: {
    environment: 'node',
    projects: [
      {
        extends: true,
        test: { name: 'entwicklung', env: { DECK_MODE: 'entwicklung' }, exclude: ['**/node_modules/**', '**/*.desktop.test.ts'] },
      },
      {
        extends: true,
        test: { name: 'desktop', env: { DECK_MODE: 'desktop' }, include: ['src/views/**/*.test.ts', 'src/lib/transport.test.ts'] },
      },
    ],
  },
});
