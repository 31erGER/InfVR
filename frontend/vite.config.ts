import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';

// Entwicklungsmodus (DEV-001): Die Oberfläche läuft in Vite, Anfragen gehen an den
// Entwicklungsserver auf der Loopback-Adresse.
const backend = process.env.INFVR_DEV ?? 'http://127.0.0.1:8787';
// Unter Docker Desktop erreichen Änderungen an eingehängten Quellen den Container nicht als
// Ereignis; tools/dev.sh lässt Vite dort regelmäßig nachsehen.
const poll = process.env.INFVR_DEV_ABFRAGEN === '1';

export default defineConfig({
  plugins: [svelte(), svelteTesting()],
  server: {
    host: '127.0.0.1',
    port: 5173,
    ...(poll ? { watch: { usePolling: true, interval: 400 } } : {}),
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
    // Die Prüfung läuft im Container; unter Docker Desktop liest er die eingehängten Quellen
    // um ein Vielfaches langsamer als ein Linux-Rechner (gemessen: ein Durchgang über den
    // Quellbaum 6,6 s statt unter 1 s). Die Grenze fängt hängende Tests, keine langsamen.
    testTimeout: 30_000,
    hookTimeout: 30_000,
    projects: [
      {
        extends: true,
        test: { name: 'entwicklung', env: { INFVR_MODE: 'entwicklung' }, exclude: ['**/node_modules/**', '**/*.desktop.test.ts'] },
      },
      {
        extends: true,
        test: { name: 'desktop', env: { INFVR_MODE: 'desktop' }, include: ['src/views/**/*.test.ts', 'src/ui/Shell.test.ts', 'src/lib/transport.test.ts'] },
      },
    ],
  },
});
