// @vitest-environment jsdom
// Ersteinrichtung und leere Ansichten (START-003, START-004) – durch die ganze Oberfläche,
// gegen einen simulierten Dienst, der sich Engines, Katalog und Presets merkt.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CatalogItem, CatalogList, EngineInstallation, ServerPreset, SetupGuide, SystemInfo } from '../lib/types';
import { idleSnapshot, installBackend } from '../test/backend';

// jsdom kennt keine Größenbeobachtung (Terminalansicht).
vi.stubGlobal('ResizeObserver', class { observe() {} unobserve() {} disconnect() {} });

const engine: EngineInstallation = {
  id: 'e1', name: 'Simulierte Engine', kind: 'mock', program: '/work/target/debug/mock-engine',
  detected_version: '1.0.0', fingerprint: 'f', default_env: {}, origin: { kind: 'external' },
};

const facts = {
  formats: ['hf-ordner'], size_bytes: 1000, architecture: 'Qwen3ForCausalLM', max_context: 32768, dtype: 'bfloat16',
  quantization: null, weight_files: 1, modified: '2026-12-01T10:00:00Z', fingerprint: 'f', problems: [],
};
const model = {
  name: 'pruefmodell',
  entry: { id: 'id-pruefmodell', location: { kind: 'path', path: '/modelle/pruefmodell' }, origin: { kind: 'manual' }, tags: [], added_at: '' },
  state: 'present', facts, source: 'einzeln aufgenommen',
  engines: [{ engine_id: 'e1', name: 'Simulierte Engine', kind: 'mock', usable: true }],
  preset_count: 0, last_used: null, running: false,
} as unknown as CatalogItem;

const desktop: SystemInfo = {
  mode: 'desktop', version: '0.1.0', container: false, model_root: '/modelle', model_mounts: [],
  secret_store: 'Schlüsselbund des Betriebssystems', secrets_persistent: true,
};

let engines: EngineInstallation[] = [];
let items: CatalogItem[] = [];
let presets: ServerPreset[] = [];
let guide: SetupGuide = 'guide';
let info: SystemInfo = desktop;

const settings = () => ({
  settings: { ring_lines: 5000, session_logs: false, log_sessions_kept: 20, setup_guide: guide },
  describe_ring: 'etwa 1,0 MB',
  estimate: { ring_typical_bytes: 1, ring_max_bytes: 2 },
});
const catalog = (): CatalogList => ({
  items, sources: [],
  scan: { running: false, visited: 0, found: 0, current: null, skipped: [], finished_at: null, cancelled: false },
  file_error: null, total_bytes: 0, hidden: [], formats: [],
});
const schema = {
  schema: {
    source: 'introspection',
    sections: [{ key: '', repeatable: false, params: [{ name: '--port', aliases: [], value_type: { kind: 'integer' }, default: 8000, help: 'Port.', deprecated: false }] }],
  },
  from_cache: true, version: '1.0.0', changes: null,
  grouping: { warnings: [], groups: [{ id: 'essential', title: 'Wesentliches', params: [{ key: '--port', section: '', name: '--port', priority: 1, basic: true, is_new: false }] }] },
};

const backend = installBackend((method, params: { key?: string; value?: unknown; path?: string; preset?: ServerPreset }) => {
  switch (method) {
    case 'engines.list': return engines;
    case 'presets.list': return { groups: presets.length ? [{ model: 'pruefmodell', entry: 'id-pruefmodell', presets }] : [], errors: [] };
    case 'catalog.list':
    case 'catalog.scan': return catalog();
    case 'settings.get': return settings();
    case 'settings.set':
      if (params.key === 'setup_guide') guide = params.value as SetupGuide;
      return settings();
    case 'system.info': return info;
    case 'status': return idleSnapshot;
    case 'telemetry.read': return { gpus: [], samples: 0, notes: [] };
    case 'recipes.list': return [];
    case 'secrets.list': return { store: 'Schlüsselbund', persistent: true, secrets: [] };
    case 'engines.register':
      engines = [engine];
      return { installation: engine, prerequisites: [] };
    case 'fs.browse': return { path: params.path ?? '/modelle', parent: '/', dirs: [{ name: 'pruefmodell', model: true }], files: [] };
    case 'catalog.probe':
      return { location: { kind: 'path', path: params.path }, name: 'pruefmodell', state: 'present', facts, engines: model.engines, existing: null };
    case 'catalog.add':
      items = [model];
      return model;
    case 'engines.schema': return schema;
    case 'command.preview': return { line: 'mock-engine serve /modelle/pruefmodell', segments: [], config_file: null, endpoint_url: 'http://127.0.0.1:8000' };
    case 'presets.check': return [];
    case 'presets.save':
      presets = [params.preset!];
      return params.preset;
    case 'server.start': return { state: { state: 'starting', pid: 7, stage: 'lädt', started_at_ms: Date.now() }, warnings: [] };
    default: return null;
  }
});

const { store } = await import('../lib/store.svelte');
const { default: App } = await import('../App.svelte');

const called = (m: string) => backend.calls.filter((c) => c.method === m);
// Reiter der Kopfzeile (auch Ansichten haben Schaltflächen dieses Namens)
const tab = (name: string) => fireEvent.click(within(document.querySelector('nav')!).getByRole('button', { name }));
const step = (id: string) => screen.getByTestId(`setup-${id}`);

async function open() {
  render(App);
  await waitFor(() => expect(store.loaded).toBe(true));
  // Erst mit der Verbindung ist der erste Stand des Dienstes da; ein später eintreffender
  // überschriebe sonst, was der Test danach meldet.
  await waitFor(() => expect(store.connected).toBe(true));
}

beforeEach(() => {
  backend.reset();
  engines = [];
  items = [];
  presets = [];
  guide = 'guide';
  info = desktop;
  Object.assign(store, {
    loaded: false, engines: [], presets: [], catalog: null, setupGuide: 'guide', info: null,
    selectedPresetId: null, navigate: null, presetSeed: null, state: { state: 'idle' }, run: null, error: null, connected: false,
  });
});

describe('Ersteinrichtung', () => {
  it('START-003/AK1: ohne Engine zeigt das Dashboard die drei Schritte als Liste, alle offen', async () => {
    await open();
    const setup = await waitFor(() => screen.getByTestId('setup'));
    expect(setup.textContent).toContain('0 von 3 erledigt');
    expect(within(setup).getAllByRole('listitem').map((li) => li.querySelector('strong')?.textContent)).toEqual(['Engine', 'Modelle', 'Erstes Preset']);
    for (const id of ['engine', 'models', 'preset']) expect(step(id).textContent).toContain('offen');
    // Der erste offene Schritt ist der nächste.
    expect(step('engine').getAttribute('aria-current')).toBe('step');
  });

  it('START-003/AK2, AK4: wer nur den Schritten folgt, erreicht einen laufenden Server der simulierten Engine', async () => {
    await open();
    // Schritt 1 führt in die Ansicht „Engines“; dort wird die Engine registriert.
    await fireEvent.click(within(await waitFor(() => step('engine'))).getByRole('button', { name: 'Zu den Engines' }));
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Vorhandene registrieren' })));
    const program = screen.getByLabelText('Pfad zum Programm der Engine');
    expect(document.activeElement).toBe(program);
    await fireEvent.input(program, { target: { value: '/work/target/debug/mock-engine' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Registrieren' }));
    await waitFor(() => expect(store.engines.length).toBe(1));

    // Zurück auf dem Dashboard ist Schritt 1 abgehakt, Schritt 2 der nächste.
    await tab('Dashboard');
    await waitFor(() => expect(step('engine').textContent).toContain('erledigt'));
    expect(step('models').getAttribute('aria-current')).toBe('step');
    await fireEvent.click(within(step('models')).getByRole('button', { name: 'Zu den Modellen' }));
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Einzelnes Modell hinzufügen' })));
    const picker = await waitFor(() => screen.getByRole('dialog'));
    await fireEvent.click(await waitFor(() => within(picker).getByRole('button', { name: 'wählen' })));
    const preview = await waitFor(() => screen.getByRole('dialog', { name: 'Erkannt' }));
    await fireEvent.click(within(preview).getByRole('button', { name: 'Aufnehmen' }));
    await waitFor(() => expect(store.catalog?.items.length).toBe(1));

    // Schritt 3 führt in „Parameter“ mit einem neuen Preset: Modell wählen, speichern, starten.
    await tab('Dashboard');
    await waitFor(() => expect(step('models').textContent).toContain('erledigt'));
    await fireEvent.click(within(step('preset')).getByRole('button', { name: 'Preset anlegen' }));
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Modell wählen' })));
    await fireEvent.click(await waitFor(() => screen.getByRole('option', { name: /pruefmodell/ })));
    await fireEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(store.allPresets().length).toBe(1));
    const start = screen.getByRole('button', { name: 'Starten' }) as HTMLButtonElement;
    await waitFor(() => expect(start.disabled).toBe(false));
    await fireEvent.click(start);
    await waitFor(() => expect(called('server.start').length).toBe(1));
    const sent = called('server.start')[0]!.params as { preset: ServerPreset };
    expect(sent.preset.engine_id).toBe('e1');
    expect(sent.preset.settings.model_ref).toBe('/modelle/pruefmodell');

    // Der Dienst meldet den Server als bereit; alle Schritte sind erledigt, die Liste ist weg.
    await backend.emit({ kind: 'state', state: { state: 'ready', pid: 7, started_at_ms: Date.now(), endpoint_url: 'http://127.0.0.1:8000' } });
    await tab('Dashboard');
    await waitFor(() => expect(within(screen.getByTestId('tile-server')).getByText('bereit')).toBeTruthy());
    expect(screen.queryByTestId('setup')).toBeNull();
    // Aufgerufen wurden nur die Wege der vorhandenen Ansichten.
    expect(called('engines.register').length).toBe(1);
    expect(called('catalog.add').length).toBe(1);
    expect(called('presets.save').length).toBe(1);
  });

  it('START-003/AK3: überspringen lässt die Liste auf dem Dashboard, ausblenden entfernt sie – beides bleibt gespeichert', async () => {
    await open();
    const setup = await waitFor(() => screen.getByTestId('setup'));
    expect(setup.textContent).toContain('Willkommen');
    await fireEvent.click(within(setup).getByRole('button', { name: 'Überspringen' }));
    await waitFor(() => expect(screen.getByTestId('setup').textContent).toContain('Erste Schritte'));
    expect(called('settings.set').at(-1)?.params).toEqual({ key: 'setup_guide', value: 'list' });
    // Das Dashboard darunter ist wieder da, die Liste steht darüber.
    expect(screen.getByTestId('empty-dashboard')).toBeTruthy();
    await fireEvent.click(within(screen.getByTestId('setup')).getByRole('button', { name: 'Ausblenden' }));
    await waitFor(() => expect(screen.queryByTestId('setup')).toBeNull());
    expect(called('settings.set').at(-1)?.params).toEqual({ key: 'setup_guide', value: 'hidden' });
  });

  it('START-003/AK3: mit registrierter Engine bleiben die offenen Schritte als Liste', async () => {
    engines = [engine];
    await open();
    const setup = await waitFor(() => screen.getByTestId('setup'));
    expect(setup.textContent).toContain('Erste Schritte');
    expect(setup.textContent).toContain('1 von 3 erledigt');
  });

  it('START-003/AK5: im Container nennt der Schritt „Modelle“ die eingehängten Ordner und wie weitere eingehängt werden', async () => {
    info = { ...desktop, mode: 'server', container: true, model_mounts: [{ path: '/modelle', empty: true }], secrets_persistent: false };
    await open();
    const hint = await waitFor(() => screen.getByTestId('setup-mounts'));
    expect(hint.textContent).toContain('/modelle (leer)');
    expect(hint.textContent).toContain('INFVR_MODELLE');
    // … und die leere Ansicht „Modelle“ ebenso.
    await tab('Modelle');
    await waitFor(() => expect(screen.getByTestId('empty-models').textContent).toContain('/modelle (leer)'));
  });
});

describe('Leere Ansichten', () => {
  const sentenceAndAction = (el: HTMLElement) => {
    const text = el.querySelector('p, span')?.textContent?.trim() ?? '';
    // ein Satz …
    expect(text.length).toBeGreaterThan(10);
    expect(text.split(/[.!?](\s|$)/).filter((t) => t && t.trim()).length).toBe(1);
    // … und mindestens eine Schaltfläche
    expect(within(el).getAllByRole('button').length).toBeGreaterThanOrEqual(1);
  };

  it('START-004/AK1, AK2: Dashboard, Parameter, Modelle und Engines nennen im leeren Zustand, was fehlt, und bieten die Aktion an', async () => {
    guide = 'hidden';
    await open();
    // Dashboard: kein Server, keine Engine
    const dashboard = await waitFor(() => screen.getByTestId('empty-dashboard'));
    sentenceAndAction(dashboard);
    expect(dashboard.textContent).toContain('keine Engine');

    await tab('Parameter');
    const editor = await waitFor(() => screen.getByTestId('empty-editor'));
    sentenceAndAction(editor);

    await tab('Modelle');
    const models = await waitFor(() => screen.getByTestId('empty-models'));
    sentenceAndAction(models);
    expect(within(models).getByRole('button', { name: 'Modellordner als Quelle hinterlegen' })).toBeTruthy();
    expect(within(models).getByRole('button', { name: 'Einzelnes Modell hinzufügen' })).toBeTruthy();

    await tab('Engines');
    const enginesView = await waitFor(() => screen.getByTestId('empty-engines'));
    sentenceAndAction(enginesView);
    expect(within(enginesView).getByRole('button', { name: 'Engine beziehen' })).toBeTruthy();
    expect(within(enginesView).getByRole('button', { name: 'Vorhandene registrieren' })).toBeTruthy();
  });

  it('START-004/AK1: die Aktion führt zur Behebung', async () => {
    guide = 'hidden';
    await open();
    // Dashboard ohne Engine → Engines
    await fireEvent.click(within(await waitFor(() => screen.getByTestId('empty-dashboard'))).getByRole('button', { name: 'Engine einrichten' }));
    await waitFor(() => expect(screen.getByTestId('empty-engines')).toBeTruthy());
    // Parameter ohne Engine → Engines
    await tab('Parameter');
    await fireEvent.click(within(await waitFor(() => screen.getByTestId('empty-editor'))).getByRole('button'));
    await waitFor(() => expect(screen.getByTestId('empty-engines')).toBeTruthy());
    // Modelle → Auswahl eines Ordners
    await tab('Modelle');
    await fireEvent.click(within(await waitFor(() => screen.getByTestId('empty-models'))).getByRole('button', { name: 'Modellordner als Quelle hinterlegen' }));
    await waitFor(() => expect(screen.getByRole('dialog')).toBeTruthy());
  });

  it('START-004/AK1: mit Engine, aber ohne Preset oder ohne Server nennt das Dashboard den nächsten Schritt', async () => {
    guide = 'hidden';
    engines = [engine];
    await open();
    const empty = await waitFor(() => screen.getByTestId('empty-dashboard'));
    expect(empty.textContent).toContain('kein Preset');
    await fireEvent.click(within(empty).getByRole('button', { name: 'Preset anlegen' }));
    await waitFor(() => expect(screen.getByLabelText('Name des Presets')).toBeTruthy());

    // Mit Preset: wählen und starten
    store.presets = [{ model: 'pruefmodell', entry: null, presets: [{ id: 'p1', name: 'Erstes', engine_id: 'e1', settings: { model_ref: 'm', values: {}, env: {}, raw_extra: [], secret_env: {} }, schema_version_snapshot: '', updated_at: '' }] }];
    await tab('Dashboard');
    const withPreset = await waitFor(() => screen.getByTestId('empty-dashboard'));
    expect(within(withPreset).getByRole('button', { name: 'Preset wählen und starten' })).toBeTruthy();
    // Läuft ein Server, ist die Ansicht nicht leer.
    await backend.emit({ kind: 'state', state: { state: 'ready', pid: 7, started_at_ms: Date.now(), endpoint_url: 'http://127.0.0.1:8000' } });
    await waitFor(() => expect(screen.queryByTestId('empty-dashboard')).toBeNull());
  });

  it('START-004/AK2: ein Filter ohne Treffer zeigt keine leere Liste, sondern hebt sich per Schaltfläche auf', async () => {
    guide = 'hidden';
    engines = [engine];
    items = [model];
    await open();
    await tab('Modelle');
    await waitFor(() => screen.getByTestId('entry-pruefmodell'));
    await fireEvent.input(screen.getByLabelText('Katalog durchsuchen'), { target: { value: 'gibt-es-nicht' } });
    const empty = await waitFor(() => screen.getByTestId('empty-filter'));
    await fireEvent.click(within(empty).getByRole('button', { name: 'Filter zurücksetzen' }));
    await waitFor(() => expect(screen.getByTestId('entry-pruefmodell')).toBeTruthy());
  });
});
