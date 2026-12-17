// @vitest-environment jsdom
// Bevorzugtes Template je Modell (CMD-008) und Namen am Modell-Endpunkt (GW-003, GW-013) in
// Liste der Templates, Editor und Katalog – durch die ganze Oberfläche gegen einen simulierten Dienst.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CatalogItem, CatalogList, EngineInstallation, ServerPreset, SystemInfo } from '../lib/types';
import { idleSnapshot, installBackend } from '../test/backend';

vi.stubGlobal('ResizeObserver', class { observe() {} unobserve() {} disconnect() {} });

const engine: EngineInstallation = {
  id: 'e1', name: 'Radiance', kind: 'radiance', program: '/x/radiance',
  detected_version: '2.7.0', fingerprint: 'f', default_env: {}, origin: { kind: 'external' },
};
const model = {
  name: 'qwen',
  entry: { id: 'id-qwen', location: { kind: 'path', path: '/modelle/qwen' }, origin: { kind: 'manual' }, tags: [], added_at: '' },
  state: 'present',
  facts: null,
  source: 'einzeln aufgenommen',
  engines: [{ engine_id: 'e1', name: 'Radiance', kind: 'radiance', usable: true }],
  preset_count: 2, last_used: null, running: false,
} as unknown as CatalogItem;
const info: SystemInfo = {
  mode: 'desktop', version: '0.1.0', container: false, model_root: '/modelle', model_mounts: [],
  secret_store: 'Schlüsselbund', secrets_persistent: true,
};

function preset(id: string, name: string, standard: boolean): ServerPreset {
  return {
    id, name, engine_id: 'e1',
    settings: { model_ref: '/modelle/qwen', model_entry: 'id-qwen', values: {}, env: {}, raw_extra: [], secret_env: {} },
    schema_version_snapshot: '2.7.0', updated_at: '', default_for_model: standard,
  };
}

let presets: ServerPreset[] = [];
let ownSwitching = true;
const catalog = (): CatalogList => ({
  items: [model], sources: [],
  scan: { running: false, visited: 0, found: 0, current: null, skipped: [], finished_at: null, cancelled: false },
  file_error: null, total_bytes: 0, hidden: [], formats: [],
});

const backend = installBackend((method, params: { preset?: ServerPreset; id?: string }) => {
  switch (method) {
    case 'engines.list': return [engine];
    case 'presets.list': return { groups: [{ model: 'qwen', entry: 'id-qwen', presets }], errors: [] };
    case 'catalog.list':
    case 'catalog.scan': return catalog();
    case 'settings.get':
    case 'settings.set':
      return { settings: { ring_lines: 5000, session_logs: false, log_sessions_kept: 20, setup_guide: 'hidden' }, describe_ring: '', estimate: { ring_typical_bytes: 1, ring_max_bytes: 2 } };
    case 'system.info': return info;
    case 'status': return idleSnapshot;
    case 'telemetry.read': return { gpus: [], samples: 0, notes: [] };
    case 'engines.schema':
      return {
        schema: { source: 'help_output', sections: [{ key: 'models', repeatable: true, params: [{ name: 'model', aliases: [], value_type: { kind: 'string' }, default: null, help: '', deprecated: false }] }] },
        from_cache: true, version: '2.7.0', changes: null, grouping: { warnings: [], groups: [] },
        own_model_switching: ownSwitching,
      };
    case 'command.preview': return { line: 'radiance serve', segments: [], config_file: 'models: {}', endpoint_url: 'http://127.0.0.1:8000' };
    case 'presets.check': return [];
    case 'presets.save': {
      const p = params.preset!;
      if (p.default_for_model) presets = presets.map((o) => ({ ...o, default_for_model: false }));
      presets = [...presets.filter((o) => o.id !== p.id), p];
      return p;
    }
    case 'presets.delete':
      presets = presets.filter((o) => o.id !== params.id);
      return true;
    case 'server.start': return { state: { state: 'starting', pid: 7, stage: 'lädt', started_at_ms: Date.now() }, warnings: [] };
    default: return null;
  }
});

const { store } = await import('../lib/store.svelte');
const { default: App } = await import('../App.svelte');
const { default: Editor } = await import('./Editor.svelte');
const { default: Models } = await import('./Models.svelte');
const called = (m: string) => backend.calls.filter((c) => c.method === m);

beforeEach(() => {
  backend.reset();
  presets = [preset('p1', 'Schnell', false), preset('p2', 'Lang', true)];
  ownSwitching = true;
  store.selectedPresetId = null;
  store.navigate = null;
  store.state = { state: 'idle' };
  store.engines = [engine];
  store.presets = [{ model: 'qwen', entry: 'id-qwen', presets }];
  store.catalog = catalog();
});

describe('bevorzugtes Template', () => {
  it('CMD-008/AK2: in der Liste der Templates gekennzeichnet', async () => {
    render(App);
    await waitFor(() => expect(store.loaded).toBe(true));
    await fireEvent.click(within(document.querySelector('nav')!).getByRole('button', { name: 'Templates' }));
    const aside = await waitFor(() => screen.getByRole('complementary', { name: 'Templates' }));
    const lang = within(aside).getByRole('button', { name: /Lang/ });
    const schnell = within(aside).getByRole('button', { name: /Schnell/ });
    expect(lang.textContent).toContain('bevorzugt');
    expect(schnell.textContent).not.toContain('bevorzugt');
  });

  it('CMD-008/AK2: im Katalog gekennzeichnet', async () => {
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-qwen')));
    const items = document.querySelectorAll('ul.presets li');
    expect(items.length).toBe(2);
    expect(items[0].textContent).not.toContain('bevorzugt');
    expect(items[1].textContent).toContain('Lang');
    expect(items[1].textContent).toContain('bevorzugt');
  });

  it('CMD-008/AK3: „Starten“ im Katalog startet das bevorzugte Template', async () => {
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-qwen')));
    await fireEvent.click(screen.getByRole('button', { name: 'Starten' }));
    await waitFor(() => expect(called('server.start').length).toBe(1));
    expect((called('server.start')[0].params as { preset: ServerPreset }).preset.id).toBe('p2');
  });

  it('CMD-008/AK3: ohne bevorzugtes Template verlangt „Starten“ eines', async () => {
    presets = [preset('p1', 'Schnell', false), preset('p2', 'Lang', false)];
    store.presets = [{ model: 'qwen', entry: 'id-qwen', presets }];
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-qwen')));
    await fireEvent.click(screen.getByRole('button', { name: 'Starten' }));
    const choose = await waitFor(() => screen.getByTestId('choose-standard'));
    expect(called('server.start').length).toBe(0);
    await fireEvent.click(within(choose).getByRole('button', { name: /„Schnell“ als bevorzugt markieren und starten/ }));
    await waitFor(() => expect(called('server.start').length).toBe(1));
    expect((called('presets.save')[0].params as { preset: ServerPreset }).preset.default_for_model).toBe(true);
  });

  it('CMD-008/AK4: vor dem Löschen des bevorzugten Templates ein Hinweis', async () => {
    store.selectedPresetId = 'p2';
    render(Editor);
    await waitFor(() => screen.getByRole('button', { name: 'Löschen' }));
    window.confirm = vi.fn(() => false);
    await fireEvent.click(screen.getByRole('button', { name: 'Löschen' }));
    expect(String(vi.mocked(window.confirm).mock.calls[0][0])).toContain('Es ist das bevorzugte Template seines Modells.');
    expect(called('presets.delete').length).toBe(0);
  });

  it('CMD-008/AK1, GW-003/AK1: als bevorzugt markieren und Modellnamen im Editor setzen', async () => {
    store.selectedPresetId = 'p1';
    render(Editor);
    const fields = await waitFor(() => screen.getByTestId('endpoint-fields'));
    await fireEvent.click(within(fields).getByRole('checkbox', { name: /Bevorzugt für dieses Modell/ }));
    const name = within(fields).getByLabelText(/Modellname in der Anfrage/) as HTMLInputElement;
    name.value = 'coder';
    await fireEvent.change(name);
    const more = within(fields).getByLabelText(/Weitere Modellnamen/) as HTMLInputElement;
    more.value = 'schnell';
    await fireEvent.change(more);
    await fireEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(called('presets.save').length).toBe(1));
    const saved = (called('presets.save')[0].params as { preset: ServerPreset }).preset;
    expect(saved.default_for_model).toBe(true);
    expect(saved.aliases).toEqual(['coder', 'schnell']);
  });

  it('GW-013/AK2: „Nur ein Modell gleichzeitig“ nur bei Engines mit eigenem Modellwechsel', async () => {
    store.selectedPresetId = 'p1';
    const first = render(Editor);
    const fields = await waitFor(() => screen.getByTestId('endpoint-fields'));
    await waitFor(() => within(fields).getByRole('checkbox', { name: /Nur ein Modell gleichzeitig/ }));
    first.unmount();
    ownSwitching = false;
    render(Editor);
    const other = await waitFor(() => screen.getByTestId('endpoint-fields'));
    await waitFor(() => expect(called('engines.schema').length).toBeGreaterThan(1));
    expect(within(other).queryByRole('checkbox', { name: /Nur ein Modell gleichzeitig/ })).toBeNull();
  });
});
