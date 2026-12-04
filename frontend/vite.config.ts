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
  test: { environment: 'node' },
});
