// @vitest-environment jsdom
// Einrichtungsassistent und leere Ansichten (START-003, START-004) – durch die ganze Oberfläche,
// gegen einen simulierten Dienst, der sich Engines, Katalog und Templates merkt.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CatalogItem, CatalogList, EngineInstallation, EngineOption, EngineOptions, FolderCheck, Folders, GatewayStatus, ServerPreset, SetupGuide, SystemInfo } from '../lib/types';
import { RpcFailure, idleSnapshot, installBackend } from '../test/backend';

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
let gatewayOn = false;
/** Antwort auf die Testanfrage; ein Text heißt Fehler */
let answer: string | null = null;
/** Auftrag, mit dem `engines.install` antwortet */
let installJob: unknown = null;

const option = (over: Partial<EngineOption>): EngineOption => ({
  kind: 'mock', engine: 'Simulierte Engine', variant: 'bild', title: 'In Docker', description: 'Läuft im Container.', source: 'docker.io/beispiel',
  runtime: 'container', fits: true, recommended: false, reason: '', needs: [], blocked: false, ...over,
});
let options: EngineOptions = { gpus: [], options: [] };
let modelDir = '';
let templateDir = '';
/** Ordner, die es nicht gibt */
let missing: string[] = [];

const folders = (): Folders => ({
  models: modelDir || '/daten/modelle', models_chosen: !!modelDir, engines: [],
  templates: templateDir || '/konfig/presets', templates_chosen: !!templateDir,
  templates_suggested: modelDir && !templateDir ? modelDir.replace(/\/[^/]+$/, '/templates') : null,
  template_count: presets.length,
});
/** `…/pruefmodell` ist ein Modell, alles andere ein Ordner mit zwei Modellen */
const folderCheck = (path: string): FolderCheck => {
  const state = missing.includes(path) ? 'missing' : path.endsWith('pruefmodell') ? 'model' : 'ok';
  const found = state === 'ok' ? 20 : 0;
  return {
    path, state, writable: true, found, incomplete: false,
    formats: found ? [{ title: 'GGUF', count: 19 }, { title: 'Hugging-Face-Ordner', count: 1 }] : [],
    engines: found ? [{ engine_id: 'e1', name: 'Simulierte Engine', kind: 'mock', usable: 1, reads: ['Hugging-Face-Ordner'] }] : [],
  };
};

const gateway = (): GatewayStatus => ({
  enabled: gatewayOn, address: gatewayOn ? 'http://127.0.0.1:8788/v1' : null, error: null, state: gatewayOn ? { kind: 'idle' } : { kind: 'off' },
  locked: false, running: 0, waiting: 0, models: [], history: [],
});
/** mitgeliefertes Template zu einem Eintrag der Empfehlungsliste */
const shipped = {
  template: {
    id: 'pruef-vorlage', title: 'Prüfmodell, abgestimmt', engine: 'mock', entry: 'pruef', model_name: 'pruef', checked: false, source: 'q',
    provisional: [], values: {}, variants: [],
  },
  origin: 'shipped', file: '',
};
/** mitgelieferte Templates ohne Eintrag: für jedes Modell der Engine */
let general: unknown[] = [];
const recommendations = {
  version: 1, origin: 'shipped', notes: [],
  entries: [
    {
      entry: {
        id: 'pruef', group: 'Modelle', title: 'Prüfmodell', action: 'hf_download', source_url: 'https://huggingface.co/x/y', engine: 'mock',
        why: 'klein', repo: 'x/y', file: 'pruef.rad', disk_bytes: 2 * 1024 ** 3, vram_mib: 3072, checked: [],
      },
      state: { kind: 'not_installed' },
    },
  ],
};
const loaded = () =>
  ({ ...model, name: 'Prüfmodell', recommendation: 'pruef', entry: { ...model.entry, id: 'id-pruef', location: { kind: 'path', path: '/modelle/pruef.rad' } } }) as unknown as CatalogItem;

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
  grouping: { warnings: [], groups: [{ id: 'essential', title: 'Wesentliches', hint: '', params: [{ key: '--port', section: '', name: '--port', priority: 1, basic: true, is_new: false }] }] },
};

interface Params {
  key?: string;
  value?: unknown;
  path?: string;
  preset?: ServerPreset;
  confirm?: boolean;
  create?: boolean;
  id?: string;
  name?: string;
  model?: string;
  model_path?: string;
}
const backend = installBackend((method, params: Params) => {
  switch (method) {
    case 'engines.list': return engines;
    case 'presets.list': return { groups: presets.length ? [{ model: 'pruefmodell', entry: 'id-pruefmodell', presets }] : [], errors: [] };
    case 'catalog.list':
    case 'catalog.scan': return catalog();
    case 'settings.get': return settings();
    case 'settings.set':
      if (params.key === 'setup_guide') guide = params.value as SetupGuide;
      if (params.key === 'gateway_enabled') gatewayOn = !!params.value;
      if (params.key === 'download_dir') {
        modelDir = params.value as string;
        items = [model];
      }
      if (params.key === 'template_dir') templateDir = params.value as string;
      return settings();
    case 'folders.get': return folders();
    case 'folders.check':
      if (params.create) missing = missing.filter((m) => m !== params.path);
      return folderCheck(params.path!);
    case 'presets.delete':
      presets = presets.filter((p) => p.id !== params.id);
      return null;
    case 'system.info': return info;
    case 'status': return idleSnapshot;
    case 'telemetry.read': return { gpus: [], samples: 0, notes: [] };
    case 'recipes.list': return [];
    case 'setup.engines': return options;
    case 'engines.install': return installJob;
    case 'system.fix': return { terminal: 'konsole', command: 'sudo apt install docker.io' };
    case 'gateway.status': return gateway();
    case 'templates.list': return { templates: [...general, shipped], errors: [] };
    case 'recommendations.list': return recommendations;
    case 'downloads.list': return [];
    case 'downloads.start':
      return params.confirm
        ? { id: 'd1', entry: 'pruef', title: 'Prüfmodell', state: 'running', bytes_done: 0, bytes_total: 100, message: '', command: 'hf download x/y', target: '/modelle' }
        : { confirm: { entry: 'pruef', title: 'Prüfmodell', source: 'x/y', size_bytes: 1, size: '2,0 GiB', target: '/modelle', command: 'hf download x/y', free_bytes: 10 * 1024 ** 3 } };
    case 'templates.preset': {
      const preset = { id: 'p-vorlage', name: params.name ?? 'Prüfmodell, abgestimmt', engine_id: 'e1', aliases: ['pruef'], settings: { model_ref: params.model_path ?? null, values: {}, env: {}, raw_extra: [], secret_env: {} }, schema_version_snapshot: '', updated_at: '' } as ServerPreset;
      presets = [...presets, preset];
      return { preset, unset: [], deviations: [], notes: [] };
    }
    case 'gateway.test':
      if (answer) throw new RpcFailure({ kind: 'io', message: answer });
      return { model: params.model, text: `Ich bin ${params.model}.`, raw: [], completion_tokens: 5, total_ms: 100, ttft_ms: 10, tpot_ms: 10, tokens_per_s: 42 };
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
      presets = [...presets.filter((p) => p.id !== params.preset!.id), params.preset!];
      return params.preset;
    case 'server.start': return { state: { state: 'starting', pid: 7, stage: 'lädt', started_at_ms: Date.now() }, warnings: [] };
    default: return null;
  }
});

const { store } = await import('../lib/store.svelte');
const { default: App } = await import('../App.svelte');
const { emptyDraft, startChoice } = await import('../lib/setup');

const called = (m: string) => backend.calls.filter((c) => c.method === m);
// Reiter der Kopfzeile (auch Ansichten haben Schaltflächen dieses Namens)
const tab = (name: string) => fireEvent.click(within(document.querySelector('nav')!).getByRole('button', { name }));
const step = (id: string) => screen.getByTestId(`setup-${id}`);
const click = (el: HTMLElement, name: string | RegExp) => fireEvent.click(within(el).getByRole('button', { name }));
const isOpen = (id: string) => step(id).getAttribute('aria-current') === 'step';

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
  general = [];
  guide = 'guide';
  info = desktop;
  gatewayOn = false;
  answer = null;
  modelDir = templateDir = '';
  missing = [];
  options = { gpus: [], options: [] };
  Object.assign(store, {
    setupOpen: false, setup: startChoice([]), setupDraft: emptyDraft(), gateway: null, downloads: [], job: null, notices: [],
    loaded: false, engines: [], presets: [], catalog: null, setupGuide: 'guide', info: null,
    selectedPresetId: null, navigate: null, presetSeed: null, state: { state: 'idle' }, run: null, error: null, connected: false,
  });
});

/** Schritt „Engine“ mit einem vorhandenen Programm */
async function registerEngine() {
  await fireEvent.input(await waitFor(() => within(step('engine')).getByLabelText(/schon auf diesem Rechner/)), { target: { value: '/work/target/debug/mock-engine' } });
  await click(step('engine'), 'Eintragen');
  await waitFor(() => expect(isOpen('model')).toBe(true));
}

describe('Einrichtungsassistent', () => {
  it('START-003/AK1, AK3: ohne Engine führt er von selbst, mit vier Schritten', async () => {
    await open();
    const setup = await waitFor(() => screen.getByTestId('setup'));
    const items = within(setup).getAllByTestId(/^setup-(engine|model|template|connect)$/);
    expect(items.map((li) => li.querySelector('strong')?.textContent)).toEqual(['Engine', 'Modell', 'Template', 'Verbinden']);
    expect(isOpen('engine')).toBe(true);
  });

  it('START-003/AK1, AK2, AK8: alle Schritte auf einer Seite bis zur Antwort über die Adresse, danach ein weiteres Modell', async () => {
    await open();
    await waitFor(() => screen.getByTestId('setup'));
    await registerEngine();
    expect(step('engine').textContent).toContain('Simulierte Engine 1.0.0');

    // Modell: von einem Ort auf dem Rechner
    await click(step('model'), 'Datei oder Ordner wählen');
    const picker = await waitFor(() => screen.getByRole('dialog'));
    await fireEvent.click(await waitFor(() => within(picker).getByRole('button', { name: 'wählen' })));
    await waitFor(() => expect(isOpen('template')).toBe(true));
    expect(step('model').textContent).toContain('pruefmodell');

    // Template: Vorgaben der Engine, Name und Modellname vorgeschlagen und änderbar
    const alias = (await waitFor(() => within(step('template')).getByLabelText('Modellname in Anfragen'))) as HTMLInputElement;
    expect(alias.value).toBe('pruefmodell');
    await fireEvent.input(alias, { target: { value: 'coder' } });
    await click(step('template'), 'Template speichern');
    await waitFor(() => expect(isOpen('connect')).toBe(true));
    const saved = (called('presets.save')[0].params as Params).preset!;
    expect(saved).toMatchObject({ name: 'pruefmodell', engine_id: 'e1', aliases: ['coder'], settings: { model_ref: '/modelle/pruefmodell', model_entry: 'id-pruefmodell' } });

    // Verbinden: Eingeschaltet wird erst auf Klick
    expect(called('settings.set')).toEqual([]);
    await click(step('connect'), 'Adresse einschalten');
    await waitFor(() => expect(step('connect').textContent).toContain('http://127.0.0.1:8788/v1'));
    expect(called('settings.set')[0].params).toEqual({ key: 'gateway_enabled', value: true });
    await click(step('connect'), 'Testanfrage senden');
    await waitFor(() => expect(screen.getByTestId('setup-answer').textContent).toContain('Ich bin coder.'));
    expect(called('gateway.test')[0].params).toMatchObject({ model: 'coder' });
    // Angaben für Clients
    expect(within(step('connect')).getByTestId('client-text').textContent).toContain('coder');
    // kein Schritt verlangte eine andere Ansicht
    expect(document.querySelector('nav [aria-current]')!.textContent).toContain('Start');

    // Weiteres Modell: Die Engine ist gewählt, offen ist das Modell.
    await click(step('connect'), 'Weiteres Modell einrichten');
    await waitFor(() => expect(isOpen('model')).toBe(true));
    await click(screen.getByTestId('setup'), 'Schließen');
    await waitFor(() => expect(screen.getByTestId('templates').textContent).toContain('coder'));
  });

  it('START-003/AK8: ein Fehler der Testanfrage steht im Schritt, der Schritt bleibt offen', async () => {
    engines = [engine];
    items = [model];
    gatewayOn = true;
    answer = 'simulierter Absturz beim Laden';
    presets = [{ id: 'p1', name: 'Erstes', engine_id: 'e1', aliases: ['erstes'], settings: { model_ref: '/modelle/pruefmodell', model_entry: 'id-pruefmodell', values: {}, env: {}, raw_extra: [], secret_env: {} }, schema_version_snapshot: '', updated_at: '' } as ServerPreset];
    await open();
    store.openSetup();
    // AK1: Vorhandenes lässt sich wählen
    await fireEvent.click(await waitFor(() => within(step('model')).getByRole('button', { name: 'pruefmodell verwenden' })));
    await fireEvent.click(await waitFor(() => within(step('template')).getByRole('button', { name: 'Erstes verwenden' })));
    await fireEvent.click(await waitFor(() => within(step('connect')).getByRole('button', { name: 'Testanfrage senden' })));
    await waitFor(() => expect(screen.getByTestId('setup-error').textContent).toContain('simulierter Absturz beim Laden'));
    expect(within(step('connect')).queryByTestId('client-text')).toBeNull();
    expect(called('presets.save')).toEqual([]);
  });

  it('START-003/AK9, MDL-018/AK1, AK2: zuerst der Modellordner, sofort geprüft; die Templates daneben', async () => {
    engines = [engine];
    await open();
    store.openSetup();
    const field = await waitFor(() => screen.getByTestId('folder-models'));
    const path = within(field).getByLabelText('Modellordner') as HTMLInputElement;
    expect(path.value).toBe('');

    // Ein Tippfehler wird genannt und nicht übernommen.
    missing = ['/home/a/ai/modells'];
    await fireEvent.input(path, { target: { value: '/home/a/ai/modells' } });
    await click(field, 'Modellordner übernehmen');
    await waitFor(() => expect(within(field).getByTestId('folder-problem').textContent).toContain('gibt es nicht'));
    expect(within(field).getByRole('button', { name: 'Ordner anlegen und übernehmen' })).toBeTruthy();
    expect(called('settings.set')).toEqual([]);

    await fireEvent.input(path, { target: { value: '/home/a/ai/models' } });
    await click(field, 'Modellordner übernehmen');
    await waitFor(() => expect(within(field).getByTestId('folder-result').textContent).toContain('20 Modelle gefunden: 19 × GGUF'));
    expect(field.textContent).toContain('Simulierte Engine kann davon 1 lesen');
    expect(called('settings.set')[0].params).toEqual({ key: 'download_dir', value: '/home/a/ai/models' });
    await fireEvent.click(await waitFor(() => within(step('model')).getByRole('button', { name: 'pruefmodell verwenden' })));

    // Der Ordner der Templates liegt daneben und gilt erst mit dem Speichern.
    const dir = (await waitFor(() => within(step('template')).getByLabelText('Ordner für Templates'))) as HTMLInputElement;
    expect(dir.value).toBe('/home/a/ai/templates');
    expect(called('settings.set')).toHaveLength(1);
    await click(step('template'), 'Template speichern');
    await waitFor(() => expect(isOpen('connect')).toBe(true));
    expect(called('settings.set')[1].params).toEqual({ key: 'template_dir', value: '/home/a/ai/templates' });
  });

  it('START-003/AK9, MDL-018/AK6: ein Ordner mit Modellen wird nicht als Modell übernommen', async () => {
    engines = [engine];
    await open();
    store.openSetup();
    const single = await waitFor(() => within(step('model')).getByLabelText('Pfad oder Kennung des Modells'));
    await fireEvent.input(single, { target: { value: '/home/a/ai/models' } });
    await click(step('model'), 'Verwenden');
    await waitFor(() => expect(screen.getByTestId('setup-note').textContent).toContain('kein einzelnes Modell'));
    expect(isOpen('model')).toBe(true);
    await click(step('model'), 'Als Modellordner übernehmen');
    await waitFor(() => expect(modelDir).toBe('/home/a/ai/models'));

    await fireEvent.input(single, { target: { value: 'quatsch' } });
    await click(step('model'), 'Verwenden');
    expect(screen.getByTestId('setup-note').textContent).toContain('Anbieter/Modell');
    await fireEvent.input(single, { target: { value: 'Qwen/Qwen3-8B' } });
    await click(step('model'), 'Verwenden');
    await waitFor(() => expect(isOpen('template')).toBe(true));
    await waitFor(() => expect((within(step('template')).getByLabelText('Name des Templates') as HTMLInputElement).value).toBe('Qwen3-8B'));
  });

  it('START-003/AK10: Auswahl und Eingaben überstehen den Wechsel zwischen Schritten und Reitern', async () => {
    engines = [engine];
    items = [model];
    await open();
    store.openSetup();
    await fireEvent.input(await waitFor(() => within(step('model')).getByLabelText('Modellordner')), { target: { value: '/angefangen' } });
    await click(step('model'), 'pruefmodell verwenden');
    const field = (label: string) => within(step('template')).getByLabelText(label) as HTMLInputElement;
    await waitFor(() => field('Name des Templates'));
    await fireEvent.input(field('Name des Templates'), { target: { value: 'Mein Coder' } });
    await fireEvent.input(field('Modellname in Anfragen'), { target: { value: 'coder' } });

    // zurück zum Modell: Auswahl und angefangene Eingabe stehen noch da
    await click(step('model'), 'Modell ändern');
    expect(isOpen('model')).toBe(true);
    expect(((await waitFor(() => within(step('model')).getByLabelText('Modellordner'))) as HTMLInputElement).value).toBe('/angefangen');
    expect(within(step('model')).getByTestId('setup-model-pruefmodell').textContent).toContain('gewählt');
    await click(step('model'), 'Beibehalten');
    await waitFor(() => expect(field('Name des Templates').value).toBe('Mein Coder'));
    expect(field('Modellname in Anfragen').value).toBe('coder');

    // anderer Reiter und geschlossener Assistent
    await tab('Modelle');
    await tab('Start');
    await waitFor(() => expect(field('Name des Templates').value).toBe('Mein Coder'));
    await click(screen.getByTestId('setup'), 'Schließen');
    store.openSetup();
    await waitFor(() => expect(field('Modellname in Anfragen').value).toBe('coder'));
    await click(step('template'), 'Template speichern');
    await waitFor(() => expect(isOpen('connect')).toBe(true));

    // Nach dem Speichern ändert der Schritt dasselbe Template.
    await click(step('template'), 'Template ändern');
    await waitFor(() => expect(field('Name des Templates').value).toBe('Mein Coder'));
    expect(field('Modellname in Anfragen').value).toBe('coder');
    await fireEvent.input(field('Modellname in Anfragen'), { target: { value: 'coder2' } });
    await click(step('template'), 'Änderungen speichern');
    await waitFor(() => expect(isOpen('connect')).toBe(true));
    expect(presets).toHaveLength(1);
    expect(presets[0]).toMatchObject({ name: 'Mein Coder', aliases: ['coder2'] });

    // Ein weiteres Modell beginnt leer.
    store.openSetup();
    await waitFor(() => expect(isOpen('model')).toBe(true));
    expect(((await waitFor(() => within(step('model')).getByLabelText('Modellordner'))) as HTMLInputElement).value).toBe('');
  });

  it('START-003/AK10: andere Startwerte oder ein anderes Modell ändern das eben angelegte Template, ohne ein zweites', async () => {
    engines = [engine];
    items = [model, loaded()];
    await open();
    store.openSetup();
    await fireEvent.click(await waitFor(() => within(step('model')).getByRole('button', { name: 'pruefmodell verwenden' })));
    await fireEvent.click(await waitFor(() => within(step('template')).getByRole('button', { name: 'Template speichern' })));
    await waitFor(() => expect(isOpen('connect')).toBe(true));
    const { id } = presets[0];
    await click(step('model'), 'Modell ändern');
    await click(step('model'), 'Prüfmodell verwenden');
    await waitFor(() => expect(isOpen('template')).toBe(true));
    // der unveränderte Vorschlag folgt dem Modell
    await waitFor(() => expect((within(step('template')).getByLabelText('Name des Templates') as HTMLInputElement).value).toBe('Prüfmodell, abgestimmt'));
    await click(step('template'), 'Änderungen speichern');
    await waitFor(() => expect(isOpen('connect')).toBe(true));
    expect(presets).toHaveLength(1);
    expect(presets[0]).toMatchObject({ id, name: 'Prüfmodell, abgestimmt', aliases: ['pruef'], settings: { model_ref: '/modelle/pruef.rad' } });
  });

  it('ENG-031/AK3, AK4, AK7: ein geteiltes GGUF-Modell mit dem allgemeinen Template der Engine, benannt nach dem Modell', async () => {
    engines = [engine];
    const ref = '/modelle/Gross-70B-Q4_K_M-00001-of-00003.gguf';
    items = [{ ...model, name: 'Gross-70B-Q4_K_M-00001-of-00003.gguf', entry: { ...model.entry, location: { kind: 'path', path: ref } } } as unknown as CatalogItem];
    general = [{ template: { ...shipped.template, id: 'llamacpp-gguf', title: 'Ganz auf der GPU', entry: undefined, model_name: undefined, values: { 'n-gpu-layers': 'all' } }, origin: 'shipped', file: '' }];
    await open();
    store.openSetup();
    await fireEvent.click(await waitFor(() => within(step('model')).getByRole('button', { name: /^Gross-70B.* verwenden$/ })));
    const radio = (await waitFor(() => within(step('template')).getByRole('radio', { name: /Ganz auf der GPU/ }))) as HTMLInputElement;
    expect(radio.checked).toBe(true);
    const value = (label: string) => (within(step('template')).getByLabelText(label) as HTMLInputElement).value;
    expect(value('Name des Templates')).toBe('Gross-70B-Q4_K_M');
    expect(value('Modellname in Anfragen')).toBe('gross-70b-q4-k-m');
    await click(step('template'), 'Template speichern');
    await waitFor(() => expect(isOpen('connect')).toBe(true));
    expect(called('templates.preset')[0].params).toMatchObject({ template: 'llamacpp-gguf', installation: 'e1', model_path: ref });
  });

  it('START-003/AK6: zuerst die Empfehlung mit Begründung, das Übrige auf Wunsch; ohne GPU alles', async () => {
    options = {
      gpus: ['Radeon AI PRO R9700'],
      options: [option({ recommended: true, reason: 'passt zur Radeon AI PRO R9700' }), option({ variant: 'cuda', title: 'Für NVIDIA', fits: false, reason: 'braucht eine GPU von NVIDIA' })],
    };
    await open();
    const first = await waitFor(() => screen.getByTestId('option-mock-bild'));
    expect(screen.getByTestId('setup-gpu').textContent).toContain('Radeon AI PRO R9700');
    expect(first.textContent).toContain('empfohlen');
    expect(first.textContent).toContain('passt zur Radeon AI PRO R9700');
    expect(screen.queryByTestId('option-mock-cuda')).toBeNull();
    await click(step('engine'), 'Weitere Möglichkeiten anzeigen');
    expect(screen.getByTestId('option-mock-cuda').textContent).toContain('braucht eine GPU von NVIDIA');
  });

  it('START-003/AK6: ohne erkannte GPU sagt er das und zeigt alles', async () => {
    options = { gpus: [], options: [option({ recommended: true }), option({ variant: 'cpu', title: 'Ohne GPU' })] };
    await open();
    await waitFor(() => expect(screen.getByTestId('setup-gpu').textContent).toContain('Keine GPU erkannt'));
    expect(screen.getByTestId('option-mock-cpu')).toBeTruthy();
  });

  it('START-003/AK7: fehlende Voraussetzungen stehen an der Variante, mit Knopf; danach wird erneut geprüft', async () => {
    const need = {
      area: 'Voraussetzungen', title: 'Docker', status: 'error' as const, detail: 'fehlt', remedy: null,
      fix: { engine: 'mock', prereq: 'docker', label: 'Installieren', command: 'sudo apt install docker.io' },
    };
    options = { gpus: ['R9700'], options: [option({ recommended: true, blocked: true, needs: [need] })] };
    await open();
    const card = await waitFor(() => screen.getByTestId('option-mock-bild'));
    const row = within(card).getByTestId('fix');
    expect(row.textContent).toContain('sudo apt install docker.io');
    const install = within(card).getAllByRole('button', { name: 'Installieren' })[0] as HTMLButtonElement;
    expect(install.disabled).toBe(true);
    await click(row, 'Installieren');
    await waitFor(() => expect(called('system.fix')[0].params).toEqual({ engine: 'mock', prereq: 'docker' }));
    options = { gpus: ['R9700'], options: [option({ recommended: true })] };
    await click(card, 'Erneut prüfen');
    await waitFor(() => expect((within(screen.getByTestId('option-mock-bild')).getByRole('button', { name: 'Installieren' }) as HTMLButtonElement).disabled).toBe(false));
  });

  it('START-003/AK2, AK7: Installation im Container mit Fortschritt im Schritt; die neue Engine ist danach gewählt', async () => {
    options = { gpus: ['R9700'], options: [option({ recommended: true })] };
    const job = { id: 'd9', entry: 'engine:mock/bild', title: 'In Docker', state: 'running' as const, layers_done: 1, layers_total: 4, message: '', command: 'docker pull', target: 'Docker' };
    installJob = job;
    await open();
    await click(await waitFor(() => screen.getByTestId('option-mock-bild')), 'Installieren');
    await waitFor(() => expect(within(step('engine')).getByTestId('entry-progress').textContent).toContain('1 von 4 Schichten'));
    await backend.emit({ kind: 'download', job: { ...job, message: '9ec5abaf: Downloading 120MB/460MB' } });
    await waitFor(() => expect(within(step('engine')).getByTestId('entry-output').textContent).toContain('120MB/460MB'));
    engines = [engine];
    await backend.emit({ kind: 'download', job: { ...job, state: 'done' } });
    await waitFor(() => expect(isOpen('model')).toBe(true));
    expect(store.setup.engine).toBe('e1');
  });

  it('START-003/AK2, AK7: Installation ohne Container: Schritt und mitlaufende Ausgabe; nach einem Fehler bleiben Grund und Ausgabe an der Variante', async () => {
    options = { gpus: ['R9700'], options: [option({ recommended: true, runtime: 'local', variant: 'lokal' })] };
    const job = { id: 'j1', kind: 'install' as const, engine: 'mock', variant: 'lokal', title: 'Lokal', state: { state: 'running' as const, step: 2, step_count: 3, step_title: 'Entpacken' } };
    installJob = job;
    await open();
    await click(await waitFor(() => screen.getByTestId('option-mock-lokal')), 'Installieren');
    await backend.emit({ kind: 'job', job });
    await waitFor(() => expect(screen.getByTestId('setup-progress').textContent).toContain('Schritt 2 von 3: Entpacken'));
    await backend.emit({ kind: 'job_output', text: 'Teil 1 von 1 wird geladen\r\n' });
    const card = screen.getByTestId('option-mock-lokal');
    await waitFor(() => expect(within(card).getByTestId('setup-output').textContent).toContain('Teil 1 von 1 wird geladen'));
    expect(within(card).getByTestId('setup-output').closest('details')).toBeNull();
    await backend.emit({ kind: 'job', job: { ...job, state: { state: 'failed', message: 'kein Platz' } } });
    await waitFor(() => expect(screen.getByTestId('setup-failed').textContent).toContain('kein Platz'));
    expect(isOpen('engine')).toBe(true);
    expect(within(card).getByTestId('setup-failed')).toBeTruthy();
    expect(within(card).getByTestId('setup-output').textContent).toContain('Teil 1 von 1 wird geladen');
    expect((within(card).getByRole('button', { name: 'Installieren' }) as HTMLButtonElement).disabled).toBe(false);
  });

  it('START-003/AK7: läuft beim Öffnen schon eine Installation, zeigt der Schritt sie', async () => {
    options = { gpus: ['R9700'], options: [option({ recommended: true, runtime: 'local', variant: 'lokal' })] };
    await open();
    await waitFor(() => screen.getByTestId('option-mock-lokal'));
    await backend.emit({ kind: 'job', job: { id: 'j7', kind: 'install', engine: 'mock', variant: 'lokal', title: 'Lokal', state: { state: 'running', step: 1, step_count: 2, step_title: 'Laden' } } });
    await waitFor(() => expect(screen.getByTestId('setup-progress').textContent).toContain('Schritt 1 von 2: Laden'));
    expect(screen.getByTestId('setup-output')).toBeTruthy();
  });

  it('START-003/AK2: ein Modell der Empfehlungsliste laden; danach ist es gewählt und sein mitgeliefertes Template vorgeschlagen', async () => {
    engines = [engine];
    await open();
    store.openSetup();
    await fireEvent.click(within(await waitFor(() => screen.getByTestId('setup-load-pruef'))).getByRole('button', { name: 'Laden' }));
    await fireEvent.click(within(await waitFor(() => screen.getByTestId('download-confirm'))).getByRole('button', { name: 'Laden' }));
    await waitFor(() => expect(within(step('model')).getByTestId('entry-progress')).toBeTruthy());
    items = [loaded()];
    await backend.emit({ kind: 'catalog_changed' });
    await waitFor(() => expect(isOpen('template')).toBe(true));
    const radio = (await waitFor(() => within(step('template')).getByRole('radio', { name: /Prüfmodell, abgestimmt/ }))) as HTMLInputElement;
    expect(radio.checked).toBe(true);
    await click(step('template'), 'Template speichern');
    await waitFor(() => expect(isOpen('connect')).toBe(true));
    expect(called('templates.preset')[0].params).toMatchObject({ template: 'pruef-vorlage', installation: 'e1', model_path: '/modelle/pruef.rad' });
    expect(step('template').textContent).toContain('pruef');
  });

  it('START-003/AK3: überspringbar, ausblendbar und von Startseite und „Engines“ aus wieder aufrufbar', async () => {
    await open();
    await click(await waitFor(() => screen.getByTestId('setup')), 'Überspringen');
    await waitFor(() => expect(screen.queryByTestId('setup')).toBeNull());
    expect(called('settings.set').at(-1)?.params).toEqual({ key: 'setup_guide', value: 'hidden' });
    await click(screen.getByTestId('empty-dashboard'), 'Modell einrichten');
    await waitFor(() => expect(screen.getByTestId('setup')).toBeTruthy());
    await click(screen.getByTestId('setup'), 'Überspringen');
    await tab('Engines');
    await click(await waitFor(() => screen.getByTestId('empty-engines')), 'Mit dem Assistenten einrichten');
    await waitFor(() => expect(screen.getByTestId('setup')).toBeTruthy());
  });

  it('START-003/AK5: im Container nennt der Schritt „Modell“ die eingehängten Ordner und wie weitere eingehängt werden', async () => {
    info = { ...desktop, mode: 'server', container: true, model_mounts: [{ path: '/modelle', empty: true }], secrets_persistent: false };
    engines = [engine];
    await open();
    store.openSetup();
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

    await tab('Templates');
    const editor = await waitFor(() => screen.getByTestId('empty-editor'));
    sentenceAndAction(editor);

    await tab('Modelle');
    const models = await waitFor(() => screen.getByTestId('empty-models'));
    sentenceAndAction(models);
    expect(within(models).getByRole('button', { name: 'Modellordner wählen' })).toBeTruthy();
    expect(within(models).getByRole('button', { name: 'Einzelnes Modell hinzufügen' })).toBeTruthy();

    await tab('Engines');
    const enginesView = await waitFor(() => screen.getByTestId('empty-engines'));
    sentenceAndAction(enginesView);
    expect(within(enginesView).getByRole('button', { name: 'Mit dem Assistenten einrichten' })).toBeTruthy();
    expect(within(enginesView).getByRole('button', { name: 'Vorhandene eintragen' })).toBeTruthy();
  });

  it('START-004/AK1: die Aktion führt zur Behebung', async () => {
    guide = 'hidden';
    await open();
    // Startseite und Templates ohne Engine → Assistent
    await click(await waitFor(() => screen.getByTestId('empty-dashboard')), 'Modell einrichten');
    await waitFor(() => expect(screen.getByTestId('setup')).toBeTruthy());
    store.setupOpen = false;
    await tab('Templates');
    await fireEvent.click(within(await waitFor(() => screen.getByTestId('empty-editor'))).getByRole('button'));
    await waitFor(() => expect(screen.getByTestId('setup')).toBeTruthy());
    store.setupOpen = false;
    // Modelle → Auswahl eines Ordners
    await tab('Modelle');
    await fireEvent.click(within(await waitFor(() => screen.getByTestId('empty-models'))).getByRole('button', { name: 'Modellordner wählen' }));
    await waitFor(() => expect(screen.getByRole('dialog')).toBeTruthy());
  });

  it('START-004/AK1: mit Engine, aber ohne Template führt die Startseite in den Assistenten', async () => {
    guide = 'hidden';
    engines = [engine];
    await open();
    const empty = await waitFor(() => screen.getByTestId('empty-dashboard'));
    expect(empty.textContent).toContain('kein Template');
    await click(empty, 'Modell einrichten');
    // Die einzige Engine ist schon gewählt.
    await waitFor(() => expect(isOpen('model')).toBe(true));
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
