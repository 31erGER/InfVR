// @vitest-environment jsdom
// Dashboard als Kacheln im Raster (UI-003, Spec v1.7 §6.2).
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import { parseCss, selectors } from '../lib/css';
import type { GatewayStatus, Telemetry } from '../lib/types';
import { installBackend } from '../test/backend';
import { depthProblems, expectDepthOnlyOnControls } from '../test/depth';

let telemetry: Telemetry;
let gateway: GatewayStatus | null;

const gpu = (index: number) => ({
  index,
  vendor: 'amd',
  name: `GPU ${index}`,
  vram_used_bytes: 8 * 1024 ** 3,
  vram_total_bytes: 32 * 1024 ** 3,
  utilization_pct: 40,
  temperature_c: 60,
  power_w: 200,
});

installBackend((method) => {
  switch (method) {
    case 'telemetry.read':
      return telemetry;
    case 'gateway.status':
      return gateway;
    default:
      return null;
  }
});

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

const { store } = await import('../lib/store.svelte');
const { default: Dashboard } = await import('./Dashboard.svelte');

const tiles = () => [...document.querySelectorAll('[data-testid="bento"] section[aria-label]')].map((s) => s.getAttribute('aria-label')!.replace(/ GPU \d+$/, ''));

const gatewayOn: GatewayStatus = {
  enabled: true,
  address: 'http://127.0.0.1:8788/v1',
  error: null,
  locked: false,
  running: 0,
  waiting: 0,
  models: ['qwen'],
  history: [],
  state: { kind: 'idle' },
} as unknown as GatewayStatus;

beforeEach(() => {
  telemetry = { samples: 1, notes: [], gpus: [gpu(0)] } as unknown as Telemetry;
  gateway = null;
  store.gateway = null;
  store.loaded = true;
  store.setupGuide = 'hidden';
  store.engines = [{ id: 'e' } as any];
  store.presets = [];
  store.state = { state: 'ready', pid: 7, started_at_ms: 0, endpoint_url: 'http://127.0.0.1:8000' } as any;
  store.run = {
    preset_id: 'p1',
    label: 'Qwen · Langer Kontext',
    command_line: 'vllm serve /m/q --max-model-len 32768 --enforce-eager',
    segments: [
      { kind: 'program', text: 'vllm serve' },
      { kind: 'model', text: '/m/q' },
      { kind: 'flag', text: '--max-model-len' },
      { kind: 'value', text: '32768' },
      { kind: 'flag', text: '--enforce-eager' },
    ],
  } as any;
});

describe('Dashboard', () => {
  it('UI-003/AK1: je eine Kachel für Server, GPU-Werte, Terminal, Testanfrage, aktive Parameter und letzte Wechsel', async () => {
    store.gateway = gatewayOn;
    render(Dashboard);
    await waitFor(() => expect(tiles()).toContain('GPU-Speicher'));
    // dazu die Ereignisse der Steuerungsebene am Modell-Endpunkt (UI-008/AK2)
    expect(tiles()).toEqual(['Server', 'GPU-Speicher', 'Auslastung', 'Temperatur und Leistung', 'Terminal', 'Testanfrage', 'Aktive Parameter', 'Letzte Wechsel', 'Leitplanken und Wächter']);
    // aktive Parameter: Flag und Wert aus dem Befehl, der Befehl selbst bleibt sichtbar
    const params = screen.getByTestId('tile-params');
    expect(params.textContent).toContain('--max-model-len');
    expect(params.textContent).toContain('32768');
    expect(params.textContent).toContain('vllm serve /m/q --max-model-len 32768 --enforce-eager');
    expect(within(params).getByRole('button', { name: 'Template bearbeiten' })).toBeTruthy();
  });

  it('UI-003/AK1: fehlt eine Funktion, entfällt ihre Kachel; die GPU-Kacheln wiederholen sich je GPU', async () => {
    store.run = null;
    store.state = { state: 'idle' };
    telemetry = { samples: 1, notes: [], gpus: [gpu(0), gpu(1)] } as unknown as Telemetry;
    render(Dashboard);
    await waitFor(() => expect(screen.getByTestId('gpu-1')).toBeTruthy());
    expect(tiles()).toEqual([
      'Server',
      'GPU-Speicher',
      'Auslastung',
      'Temperatur und Leistung',
      'GPU-Speicher',
      'Auslastung',
      'Temperatur und Leistung',
      'Terminal',
      'Testanfrage',
    ]);
  });

  it('UI-003/AK1: ohne GPU nennt eine Kachel in einem Satz, was fehlt', async () => {
    telemetry = { samples: 1, notes: ['Kein Treiber gefunden.'], gpus: [] } as unknown as Telemetry;
    render(Dashboard);
    await waitFor(() => expect(tiles()).toContain('GPU'));
    expect(tiles()).not.toContain('GPU-Speicher');
    expect(document.querySelector('section[aria-label="GPU"]')?.textContent).toContain('Keine GPU erkannt.');
  });

  it('UI-003/AK1: der Einrichtungsassistent steht als eigene Karte statt der Kacheln', async () => {
    store.setupOpen = true;
    render(Dashboard);
    const setup = await waitFor(() => screen.getByTestId('setup'));
    expect(setup.closest('[data-testid="bento"]')).toBeNull();
    expect(setup.classList.contains('card')).toBe(true);
    store.setupOpen = false;
  });

  it('UI-002/AK3, UI-002/AK5, UI-003/AK3: Tiefe nur an Bedienelementen, schwebend nur Leiste und Dialoge', async () => {
    store.gateway = gatewayOn;
    render(Dashboard);
    await waitFor(() => expect(tiles()).toContain('GPU-Speicher'));
    expectDepthOnlyOnControls();
    // Gegenprobe: Der Helfer findet eine Anzeige mit dem Stil einer Schaltfläche.
    const fake = document.createElement('span');
    fake.className = 'primary';
    document.body.append(fake);
    expect(depthProblems().length).toBe(1);
    fake.remove();
  });
});

describe('Raster', () => {
  const style = readFileSync(resolve(__dirname, 'Dashboard.svelte'), 'utf8').match(/<style>([\s\S]*?)<\/style>/)![1];
  const rules = parseCss(style);
  const columns = (at: string[]) =>
    rules.find((r) => selectors(r).includes('.bento') && r.at.join() === at.join() && r.declarations['grid-template-columns'])?.declarations['grid-template-columns'];

  it('UI-003/AK2: ab 1100 px vier Spalten, darunter zwei, unter 640 px eine', () => {
    expect(columns([])).toBe('repeat(4, minmax(0, 1fr))');
    expect(columns(['@media (max-width: 1099.98px)'])).toBe('repeat(2, minmax(0, 1fr))');
    expect(columns(['@media (max-width: 639.98px)'])).toBe('minmax(0, 1fr)');
    // Spalten mit minmax(0, …): Inhalt drückt das Raster nicht über die Breite hinaus.
    const narrow = rules.filter((r) => r.at.join() === '@media (max-width: 639.98px)');
    const reset = narrow.flatMap(selectors);
    for (const sel of ['.server', '.params', '.bento > :global(.terminal)', '.bento > :global(.smoke)', '.bento > :global(.switches)', '.bento > :global(.target)', '.bento > :global(.events)']) {
      expect(reset, sel).toContain(sel);
    }
  });
});

describe('Zustand nicht nur durch Farbe', () => {
  it('UI-004/AK4: neben jedem Zustandspunkt steht der Zustand als Text', async () => {
    for (const state of [
      { state: 'ready', pid: 7, started_at_ms: 0, endpoint_url: 'http://127.0.0.1:8000' },
      { state: 'crashed', exit_code: 1, signal: null, last_error: 'Absturz' },
      { state: 'idle' },
    ]) {
      store.state = state as any;
      const { unmount } = render(Dashboard);
      const dots = await waitFor(() => {
        const d = [...document.querySelectorAll('.dot, .state-dot')];
        expect(d.length).toBeGreaterThan(0);
        return d;
      });
      for (const dot of dots) {
        const text = (dot.parentElement?.textContent ?? '').trim();
        expect(text, `${state.state}: Punkt ohne Text`).not.toBe('');
      }
      unmount();
    }
  });
});
