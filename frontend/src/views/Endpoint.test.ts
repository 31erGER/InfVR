// @vitest-environment jsdom
// Startseite (UI-009) und Aufbau der Oberfläche (UI-010) gegen einen simulierten Dienst.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { EngineInstallation, GatewayStatus, ServerPreset } from '../lib/types';
import { idleSnapshot, installBackend } from '../test/backend';

vi.stubGlobal('ResizeObserver', class { observe() {} unobserve() {} disconnect() {} });

const engine = (id: string, name: string): EngineInstallation =>
  ({ id, name, kind: 'radiance', program: '/x', detected_version: '2.10.1', fingerprint: 'f', default_env: {}, origin: { kind: 'external' } }) as unknown as EngineInstallation;
const preset = (id: string, name: string, engine_id: string, alias: string): ServerPreset =>
  ({ id, name, engine_id, aliases: [alias], settings: { model_ref: `/m/${id}`, values: {}, raw_extra: [], env: {} }, schema_version_snapshot: '', updated_at: '' }) as unknown as ServerPreset;

const engines = [engine('e1', 'Radiance'), engine('e2', 'vLLM')];
const presets = [
  preset('p1', 'Qwen4 schnell', 'e1', 'qwen4-35b-a3b'),
  preset('p2', 'Qwen3.8 gründlich', 'e2', 'qwen3.8-27b'),
  preset('p3', 'Verwaist', 'e9', 'alt'),
];
const on = {
  enabled: true, address: 'http://127.0.0.1:8788/v1', error: null, state: { kind: 'idle' }, locked: false, running: 0, waiting: 0, models: [], history: [],
} as unknown as GatewayStatus;
const off = { ...on, enabled: false, address: null, state: { kind: 'off' } } as unknown as GatewayStatus;

let gateway = on;
const backend = installBackend((method, params: { key?: string; value?: boolean }) => {
  switch (method) {
    case 'engines.list': return engines;
    case 'presets.list': return { groups: [{ model: 'm', entry: 'm', presets }], errors: [] };
    case 'gateway.status': return gateway;
    case 'settings.set':
      if (params.key === 'gateway_enabled') gateway = params.value ? on : off;
      return { settings: { setup_guide: 'hidden' } };
    case 'settings.get': return { settings: { setup_guide: 'hidden' } };
    case 'server.start': return { state: { state: 'starting', pid: 7, stage: 'lädt', started_at_ms: 1 }, warnings: [] };
    case 'status': return idleSnapshot;
    case 'telemetry.read': return { gpus: [], samples: 0, notes: [] };
    case 'catalog.list': return { items: [], sources: [], scan: { running: false, skipped: [] }, file_error: null, total_bytes: 0, hidden: [], formats: [] };
    default: return null;
  }
});

const { store } = await import('../lib/store.svelte');
const { default: App } = await import('../App.svelte');
const { default: Endpoint } = await import('./Endpoint.svelte');
const called = (m: string) => backend.calls.filter((c) => c.method === m);
const row = (id: string) => screen.getByTestId(`template-${id}`);
const runs = (p: ServerPreset) => {
  store.state = { state: 'ready', pid: 7, started_at_ms: 1, endpoint_url: 'http://127.0.0.1:8000' } as typeof store.state;
  store.run = { preset_id: p.id, label: p.name } as typeof store.run;
};

beforeEach(() => {
  backend.reset();
  gateway = on;
  Object.assign(store, {
    loaded: true, connected: false, connectionKnown: false, error: null, navigate: null, setupOpen: false, setupGuide: 'hidden',
    engines, presets: [{ model: 'm', entry: 'm', presets }], gateway: on, state: { state: 'idle' }, run: null,
  });
});

describe('Startseite', () => {
  it('UI-009/AK1: als Erstes Adresse und Schalter des Modell-Endpunkts; die Adresse ist kopierbar', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    render(App);
    const card = await waitFor(() => screen.getByTestId('gateway'));
    expect(document.querySelector('main section')).toBe(card);
    expect(within(card).getByRole('checkbox', { name: /eingeschaltet/ })).toBeTruthy();
    await fireEvent.click(within(card).getByRole('button', { name: 'Adresse kopieren' }));
    expect(writeText).toHaveBeenCalledWith('http://127.0.0.1:8788/v1');
  });

  it('UI-009/AK2: je Template Modellname zum Kopieren, Name, Engine und Zustand', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    runs(presets[0]!);
    render(Endpoint);
    for (const text of ['qwen4-35b-a3b', 'Qwen4 schnell', 'Radiance', 'läuft']) expect(row('p1').textContent).toContain(text);
    for (const text of ['qwen3.8-27b', 'Qwen3.8 gründlich', 'vLLM', 'startet bei Anfrage']) expect(row('p2').textContent).toContain(text);
    expect(row('p3').textContent).toContain('nicht startbar');
    await fireEvent.click(within(row('p2')).getByRole('button', { name: 'Modellname qwen3.8-27b kopieren' }));
    expect(writeText).toHaveBeenCalledWith('qwen3.8-27b');
    store.state = { state: 'starting', pid: 7, stage: 'lädt', started_at_ms: 1 } as typeof store.state;
    await waitFor(() => expect(row('p1').textContent).toContain('wird geladen'));
  });

  it('UI-009/AK3: aus heißt, dass Anfragen kein Modell erreichen; einschalten geht an dieser Stelle', async () => {
    store.gateway = off;
    render(Endpoint);
    const hint = screen.getByTestId('gateway-off');
    expect(hint.textContent).toContain('erreichen noch kein Modell');
    expect(row('p1').textContent).toContain('aus');
    await fireEvent.click(within(hint).getByRole('button', { name: 'Einschalten' }));
    await waitFor(() => expect(called('settings.set')[0]?.params).toEqual({ key: 'gateway_enabled', value: true }));
  });

  it('UI-009/AK4: aus der Zeile starten, beenden und bearbeiten; endet dafür ein Server, kommt vorher die Frage', async () => {
    const view = render(Endpoint);
    await fireEvent.click(within(row('p2')).getByRole('button', { name: 'Starten' }));
    await waitFor(() => expect(called('server.start').length).toBe(1));
    expect((within(row('p3')).getByRole('button', { name: 'Starten' }) as HTMLButtonElement).disabled).toBe(true);
    await fireEvent.click(within(row('p2')).getByRole('button', { name: 'Bearbeiten' }));
    expect(store.selectedPresetId).toBe('p2');
    expect(store.navigate).toEqual({ tab: 'templates' });
    view.unmount();

    runs(presets[0]!);
    render(Endpoint);
    expect(within(row('p1')).getByRole('button', { name: 'Stopp' })).toBeTruthy();
    await fireEvent.click(within(row('p2')).getByRole('button', { name: 'Starten' }));
    const dialog = await waitFor(() => screen.getByRole('dialog'));
    expect(dialog.textContent).toContain('Qwen4 schnell');
    expect(called('server.start').length).toBe(1);
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Beenden und starten' }));
    await waitFor(() => expect(called('server.restart').length).toBe(1));
  });

  it('UI-009/AK5: „Client verbinden“ zeigt die Angaben mit allen startbaren Modellnamen', async () => {
    render(Endpoint);
    await fireEvent.click(screen.getByRole('button', { name: 'Client verbinden' }));
    const box = screen.getByTestId('connect-client');
    for (const kind of ['Allgemein', 'Pi', 'Paperclip']) {
      await fireEvent.click(within(box).getByRole('button', { name: kind }));
      const text = within(box).getByTestId('client-text').textContent;
      expect(text).toContain('http://127.0.0.1:8788/v1');
      expect(text).toContain('qwen4-35b-a3b');
      expect(text).toContain('qwen3.8-27b');
      expect(text).not.toContain('"alt"');
    }
  });

  it('UI-009/AK6: ein laufender Wechsel steht mit seiner Stufe an der betroffenen Zeile', async () => {
    store.gateway = { ...on, state: { kind: 'switching', to: 'Qwen3.8 gründlich', stage: 'stopping' } } as GatewayStatus;
    runs(presets[0]!);
    render(Endpoint);
    expect(row('p2').textContent).toContain('wird geladen – beendet den bisherigen Server');
    expect(row('p1').textContent).not.toContain('beendet den bisherigen Server');
    store.gateway = { ...on, state: { kind: 'switching', to: 'Qwen3.8 gründlich', stage: 'starting' } } as GatewayStatus;
    await waitFor(() => expect(row('p2').textContent).toContain('lädt das Modell'));
  });
});

describe('Meldungen', () => {
  it('UI-009/AK7: ein gewöhnlicher Wechsel ist keine Warnung, eine Meldung außer der Reihe schon', async () => {
    store.notices = [];
    render(App);
    await waitFor(() => expect(store.connected).toBe(true));
    await backend.emit({ kind: 'notice', message: 'Anfrage für „qwen3.8-27b“ – Wechsel', routine: true });
    await backend.emit({ kind: 'notice', message: 'reagiert nicht, wird hart beendet', routine: false });
    await backend.emit({ kind: 'notice', message: 'reagiert nicht, wird hart beendet', routine: false });
    const tile = await waitFor(() => screen.getByTestId('tile-server'));
    await waitFor(() => expect(tile.textContent).toContain('wird hart beendet'));
    expect(tile.textContent).not.toContain('Wechsel');
    expect(tile.textContent?.split('wird hart beendet').length).toBe(2);
  });
});

describe('Aufbau', () => {
  it('UI-010/AK3: fünf Reiter; die Empfehlungsliste ist Teil von „Modelle“', async () => {
    render(App);
    const nav = document.querySelector('nav')!;
    const tabs = within(nav).getAllByRole('button').map((b) => b.textContent?.trim());
    expect(tabs).toEqual(['Start', 'Templates', 'Modelle', 'Engines', 'Statistik', 'Einstellungen']);
    await fireEvent.click(within(nav).getByRole('button', { name: 'Modelle' }));
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Marketplace' })));
    await waitFor(() => expect(screen.getByTestId('recommendations')).toBeTruthy());
  });

  it('UI-009/AK4: der Reiter „Templates“ öffnet das laufende Template und nicht ein leeres', async () => {
    store.selectedPresetId = null;
    runs(presets[1]!);
    render(App);
    await fireEvent.click(within(document.querySelector('nav')!).getByRole('button', { name: 'Templates' }));
    await waitFor(() => expect((screen.getByLabelText('Name des Templates') as HTMLInputElement).value).toBe('Qwen3.8 gründlich'));
  });

  it('UI-010/AK5: vor der ersten Verbindung „verbindet …“ und kein Fehler; erst ein Abbruch ist einer', async () => {
    render(App);
    const conn = document.querySelector('.conn') as HTMLElement;
    store.connected = false;
    store.connectionKnown = false;
    await waitFor(() => expect(conn.textContent).toContain('verbindet …'));
    expect(conn.querySelector('.error-text')).toBeNull();
    store.connectionKnown = true;
    await waitFor(() => expect(conn.textContent).toContain('keine Verbindung zum Dienst'));
  });
});
