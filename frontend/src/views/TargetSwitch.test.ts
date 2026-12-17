// @vitest-environment jsdom
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { EngineInstallation, GatewayStatus, GatewayTarget, ServerPreset } from '../lib/types';
import { idleSnapshot, installBackend } from '../test/backend';

const engine = (id: string, name: string): EngineInstallation =>
  ({
    id, name, kind: 'vllm', program: '/opt/vllm/bin/vllm', detected_version: '0.34.0', fingerprint: 'f', default_env: {}, origin: { kind: 'external' },
  }) as unknown as EngineInstallation;
const preset = (id: string, name: string, engine_id: string, model: string): ServerPreset =>
  ({ id, name, engine_id, settings: { model_ref: model, values: {}, raw_extra: [], env: {} }, schema_version_snapshot: '', updated_at: '' }) as unknown as ServerPreset;

const engines = [engine('e1', 'vLLM ROCm'), engine('e2', 'Paiton')];
const presets = [
  preset('p1', 'Qwen schnell', 'e1', '/modelle/qwen'),
  preset('p2', 'Paiton Coder', 'e2', '/modelle/coder'),
  // Engine nicht registriert: nicht startbar
  preset('p3', 'Verwaist', 'e9', '/modelle/alt'),
];
const gateway: GatewayStatus = {
  enabled: true, address: 'http://127.0.0.1:8788/v1', error: null, state: { kind: 'idle' }, locked: false, running: 0, waiting: 0, models: [], history: [],
} as unknown as GatewayStatus;

let target: GatewayTarget;
const backend = installBackend((method, params: { preset_id?: string; start?: boolean }) => {
  switch (method) {
    case 'engines.list':
      return engines;
    case 'presets.list':
      return {
        groups: [
          { model: 'Qwen', entry: 'q', presets: [presets[0]] },
          { model: 'Coder', entry: 'c', presets: [presets[1], presets[2]] },
        ],
        errors: [],
      };
    case 'gateway.status':
      return gateway;
    case 'gateway.target':
      return target;
    case 'gateway.set_target': {
      const p = presets.find((x) => x.id === params.preset_id)!;
      target = { ...target, target: { id: p.id, name: p.name } };
      return target;
    }
    case 'status':
      return idleSnapshot;
    case 'settings.get':
      return { settings: { setup_guide: 'hidden' } };
    case 'telemetry.read':
      return { gpus: [], samples: 0, notes: [] };
    default:
      return null;
  }
});

// Die Terminalansicht misst ihre Höhe; jsdom kennt ResizeObserver nicht.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

const { store } = await import('../lib/store.svelte');
const { default: App } = await import('../App.svelte');
const called = (m: string) => backend.calls.filter((c) => c.method === m);
const box = () => screen.getByTestId('target');
const tab = (name: string) => fireEvent.click(within(document.querySelector('nav')!).getByRole('button', { name }));

async function open() {
  render(App);
  await waitFor(() => expect(store.loaded).toBe(true));
  await waitFor(() => expect(store.connected).toBe(true));
  await waitFor(() => expect(store.target).not.toBeNull());
}

beforeEach(() => {
  backend.reset();
  target = { fixed_name: 'local-default', active_name: 'local-active', target: { id: 'p1', name: 'Qwen schnell' }, target_missing: null, running: null };
  Object.assign(store, { loaded: false, connected: false, target: null, state: { state: 'idle' }, run: null, error: null, navigate: null });
});

describe('Umschalter für das Ziel des festen Modellnamens', () => {
  it('UI-006/AK1: die Startseite zeigt festen Namen und Ziel, der Rahmen in jeder Ansicht das laufende Template mit Zustand', async () => {
    await open();
    store.state = { state: 'ready', pid: 7, started_at_ms: 1, endpoint_url: 'http://127.0.0.1:8000' } as typeof store.state;
    store.run = { preset_id: 'p1', label: 'Qwen schnell' } as typeof store.run;
    for (const name of ['Templates', 'Modelle', 'Engines', 'Einstellungen', 'Start']) {
      await tab(name);
      const running = screen.getByTestId('running').textContent;
      expect(running).toContain('Qwen schnell');
      expect(running).toContain('bereit');
    }
    store.state = { state: 'idle' };
    store.run = null;
    await waitFor(() => expect(screen.getByTestId('running').textContent).toContain('kein Modell geladen'));
    expect(screen.getByTestId('fixed-name').textContent).toBe('local-default');
    const what = within(box()).getByTestId('target-what');
    expect(what.textContent).toContain('vLLM ROCm');
    expect(what.textContent).toContain('Qwen');
    expect(what.textContent).toContain('Qwen schnell');
  });

  it('UI-006/AK2: ein anderes startbares Template wird Ziel und gestartet; ohne laufenden Server ohne Rückfrage', async () => {
    await open();
    const select = within(box()).getByRole('combobox') as HTMLSelectElement;
    // nur startbare Templates stehen zur Wahl
    const options = [...select.options].map((o) => o.textContent);
    expect(options.some((o) => o?.includes('Verwaist'))).toBe(false);
    await fireEvent.change(select, { target: { value: 'p2' } });
    await waitFor(() => expect(called('gateway.set_target').length).toBe(1));
    expect(called('gateway.set_target')[0]!.params).toEqual({ preset_id: 'p2', start: true });
    expect(screen.queryByRole('dialog')).toBeNull();
    await waitFor(() => expect(within(box()).getByTestId('target-what').textContent).toContain('Paiton Coder'));
  });

  it('UI-006/AK2: endet dafür ein laufender Server, fragt die Oberfläche vorher', async () => {
    await open();
    store.state = { state: 'ready', pid: 7, started_at_ms: 1, endpoint_url: 'http://127.0.0.1:8000' } as typeof store.state;
    store.run = { preset_id: 'p1', label: 'Qwen schnell' } as typeof store.run;
    const select = within(box()).getByRole('combobox') as HTMLSelectElement;
    await fireEvent.change(select, { target: { value: 'p2' } });
    const dialog = await waitFor(() => screen.getByRole('dialog'));
    expect(dialog.textContent).toContain('Qwen schnell');
    expect(called('gateway.set_target').length).toBe(0);
    // abbrechen ändert nichts
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Abbrechen' }));
    expect(called('gateway.set_target').length).toBe(0);
    await fireEvent.change(select, { target: { value: 'p2' } });
    await fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Beenden und wechseln' }));
    await waitFor(() => expect(called('gateway.set_target').length).toBe(1));
    expect(called('gateway.set_target')[0]!.params).toEqual({ preset_id: 'p2', start: true });
  });

  it('UI-006/AK3: läuft ein anderes Template als das Ziel, steht das da mit dem Angebot, es als Ziel zu setzen', async () => {
    target = { ...target, running: { id: 'p2', name: 'Paiton Coder' } };
    await open();
    const other = within(box()).getByTestId('running-other');
    expect(other.textContent).toContain('Paiton Coder');
    await fireEvent.click(within(other).getByRole('button', { name: 'Als Ziel setzen' }));
    await waitFor(() => expect(called('gateway.set_target').length).toBe(1));
    expect(called('gateway.set_target')[0]!.params).toEqual({ preset_id: 'p2', start: false });
    await waitFor(() => expect(within(box()).queryByTestId('running-other')).toBeNull());
  });

  it('UI-006/AK4: Adresse des Modell-Endpunkts und fester Name sind kopierbar', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    await open();
    const endpoint = screen.getByTestId('gateway');
    await waitFor(() => expect(within(endpoint).getByTestId('gateway-address').textContent).toContain('http://127.0.0.1:8788/v1'));
    await fireEvent.click(within(box()).getByRole('button', { name: 'Festen Namen kopieren' }));
    expect(writeText).toHaveBeenCalledWith('local-default');
    await fireEvent.click(within(endpoint).getByRole('button', { name: 'Adresse kopieren' }));
    expect(writeText).toHaveBeenCalledWith('http://127.0.0.1:8788/v1');
  });
});
