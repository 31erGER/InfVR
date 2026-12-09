// @vitest-environment jsdom
// Engine-Verwaltung in der Oberfläche (Phase 6): Updates suchen und anzeigen, Zustimmung,
// Vorversion, bestimmte Version, Eingaben vor dem Bezug, Radiance, Aktualisieren aus dem
// laufenden Betrieb.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { EngineInstallation, InstallPreview, RecipeDoc, ServerPreset, UpdateInfo, UpdateSearch } from '../lib/types';
import { installBackend } from '../test/backend';

const variant = (id: string, title: string) => ({
  id,
  title,
  description: '',
  source: 'codeberg.org/StillDeadcode/radiance',
  program: '{dir}/radiance',
  env: {},
  default_env: {},
  steps: [{ title: 'Laden', run: ['sh', '-c', 'true'] }],
  update_steps: [],
  latest: null,
  inputs: [],
});

const radiance: RecipeDoc = {
  kind: 'radiance',
  title: 'Radiance',
  text: 'format = 1\nengine = "radiance"\n',
  customized: false,
  has_template: true,
  error: null,
  recipe: {
    format: 1,
    engine: 'radiance',
    title: 'Radiance',
    prerequisites: [],
    variants: [variant('vorgebaut', 'Vorgebaut (aus dem Image)'), variant('quellcode', 'Aus dem Quellcode')],
  },
};

const update = (over: Partial<UpdateInfo>): UpdateInfo => ({
  installation_id: 'm1',
  installed: '0.34.0',
  available: '0.35.0',
  update_available: true,
  checked_at: '2026-12-09T08:00:00Z',
  error: null,
  source: 'PyPI (pypi.org/pypi/vllm/json)',
  changes: 'https://github.com/vllm-project/vllm/releases',
  searchable: true,
  managed: true,
  version_selectable: true,
  ...over,
});

let updates: UpdateInfo[] = [];
let updateSearch: UpdateSearch = 'unasked';
let previewSelectable = true;
const preset: ServerPreset = {
  id: 'p1',
  name: 'Qwen schnell',
  engine_id: 'm1',
  settings: { model_ref: '/m/q', model_entry: null, values: {}, env: {}, secret_env: {}, raw_extra: [] },
} as unknown as ServerPreset;

const backend = installBackend((method, params: any) => {
  switch (method) {
    case 'presets.list':
      return { groups: [{ model: '/m/q', entry: null, presets: [preset] }], errors: [] };
    case 'engines.list':
      return engines;
    case 'recipes.list':
      return [radiance];
    case 'settings.get':
    case 'settings.set':
      if (method === 'settings.set') updateSearch = params.value;
      return { settings: { ring_lines: 5000, session_logs: false, log_sessions_kept: 10, setup_guide: 'list', update_search: updateSearch }, expected_bytes: 0, path: '/c' };
    case 'engines.updates.list':
      return updates;
    case 'engines.updates.check':
      return updates.map((u) => ({ ...u, checked_at: '2026-12-09T10:00:00Z' }));
    case 'engines.updates.auto':
      return { searched: true, updates };
    case 'engines.updates.sources':
      return [
        { engine: 'vllm', variant: 'rocm', source: 'Paketindex von vLLM für ROCm (wheels.vllm.ai/rocm)', installed: true },
        { engine: 'radiance', variant: 'vorgebaut', source: 'Docker Hub (hub.docker.com)', installed: false },
      ];
    case 'engines.install.preview':
      return {
        customized: false,
        prerequisites: [],
        version_selectable: previewSelectable,
        inputs: [
          {
            id: 'gpu',
            title: 'GPU-Familie',
            help: 'z. B. gfx1201',
            detected: 'gfx1201',
            value: params.inputs?.gpu ?? 'gfx1201',
          },
        ],
        plan: {
          engine: 'radiance',
          variant: params.variant,
          variant_title: 'Aus dem Quellcode',
          version: params.version ?? null,
          inputs: params.inputs ?? {},
          source: 'Codeberg (codeberg.org/StillDeadcode/radiance)',
          dir: '/daten/engines/radiance-quellcode-1',
          program: '/daten/engines/radiance-quellcode-1/radiance',
          default_env: {},
          steps: [
            {
              title: 'Bauen',
              program: 'cmake',
              args: [],
              env: {},
              line: `cmake -DRAD_GPU_TARGETS=${params.inputs?.gpu ?? 'gfx1201'} v${params.version ?? '{version}'}`,
            },
          ],
        },
      } satisfies InstallPreview;
    case 'engines.schema':
      return {
        schema: { source: 'help_output', sections: [] },
        from_cache: false,
        version: '0.35.0',
        changes: { old_version: '0.34.0', new_version: '0.35.0', diff: { added: ['--neu-flag'], removed: ['--alt-flag'], changed: [] } },
        grouping: { groups: [] },
      };
    case 'presets.check':
      return [{ path: '--alt-flag', kind: { kind: 'removed' } }];
    case 'status':
      return { state: { state: 'idle' }, run: null, lines: [], partial: '', dropped: 0, ring_capacity: 5000, job: null, job_lines: [] };
    default:
      return null;
  }
});

const engines: EngineInstallation[] = [
  {
    id: 'm1',
    name: 'vLLM (ROCm)',
    kind: 'vllm',
    program: '/daten/engines/vllm-rocm-2/venv/bin/vllm',
    detected_version: '0.34.0',
    fingerprint: 'f',
    default_env: {},
    origin: {
      kind: 'managed',
      dir: '/daten/engines/vllm-rocm-2',
      variant: 'rocm',
      inputs: {},
      previous: { dir: '/daten/engines/vllm-rocm-1', program: '/x', version: '0.33.1', size_bytes: 5_831_000_000 },
    },
  },
  {
    id: 'e1',
    name: 'Selbst installiert',
    kind: 'vllm',
    program: '/opt/vllm/bin/vllm',
    detected_version: '0.34.0',
    fingerprint: 'f',
    default_env: {},
    origin: { kind: 'external' },
  },
];

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

const { store } = await import('../lib/store.svelte');
const { default: Engines } = await import('./Engines.svelte');
const { default: App } = await import('../App.svelte');
const { default: Settings } = await import('./Settings.svelte');
const { default: Dashboard } = await import('./Dashboard.svelte');

const called = (method: string) => backend.calls.filter((c) => c.method === method);

beforeEach(() => {
  backend.reset();
  updates = [update({}), update({ installation_id: 'e1', managed: false, version_selectable: false })];
  updateSearch = 'unasked';
  previewSelectable = true;
  store.engines = engines;
  store.updates = [];
  store.updateSearch = 'unasked';
  store.state = { state: 'idle' };
  store.run = null;
  store.job = null;
  store.lastUpgrade = null;
  store.presets = [{ model: '/m/q', entry: null, presets: [preset] } as any];
  window.confirm = vi.fn(() => true);
});

const card = (name: string) => screen.getByDisplayValue(name).closest('.card') as HTMLElement;

describe('Updates suchen und anzeigen', () => {
  it('ENG-019/AK1, ENG-020/AK1: auf Knopfdruck suchen; installiert, verfügbar, Zeitpunkt und Änderungen je Installation', async () => {
    render(Engines);
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Nach Updates suchen' })));
    await waitFor(() => expect(called('engines.updates.check').length).toBe(1));
    const info = await waitFor(() => within(card('vLLM (ROCm)')).getByTestId('version-info'));
    expect(info.textContent).toContain('0.34.0');
    expect(info.textContent).toContain('0.35.0');
    expect(info.textContent).toContain(new Date('2026-12-09T10:00:00Z').toLocaleString());
    const link = within(info).getByRole('link', { name: 'Änderungen' }) as HTMLAnchorElement;
    expect(link.href).toBe('https://github.com/vllm-project/vllm/releases');
    expect(info.textContent).toContain('PyPI');
  });

  it('ENG-018/AK3, AK4: Fehler der letzten Suche einsehbar; ohne Angaben im Rezept wird nicht gesucht', async () => {
    store.updates = [
      update({ error: 'Abfrage endete mit Exit-Code 6: Could not resolve host' }),
      update({ installation_id: 'e1', searchable: false, available: null, update_available: false, checked_at: null, managed: false }),
    ];
    render(Engines);
    expect(within(card('vLLM (ROCm)')).getByTestId('version-info').textContent).toContain('Could not resolve host');
    expect(within(card('Selbst installiert')).getByTestId('version-info').textContent).toContain('nennt keine Abfrage');
  });

  it('ENG-020/AK2: der Reiter Engines zeigt die Zahl der Updates; das Dashboard nur für die Engine des laufenden Servers', async () => {
    store.updates = updates;
    render(App);
    const tab = await waitFor(() => screen.getByRole('button', { name: /^Engines/ }));
    await waitFor(() => expect(tab.textContent).toContain('2'));
    // kein laufender Server: kein Hinweis
    expect(screen.queryByTestId('update-hint')).toBeNull();
  });

  it('ENG-020/AK2, AK3: Hinweis auf dem Dashboard, wenn die Engine des laufenden Servers betroffen ist – ohne Dialog', async () => {
    store.updates = [update({})];
    store.loaded = true;
    store.setupGuide = 'hidden';
    store.state = { state: 'ready', pid: 1, started_at_ms: 0, endpoint_url: 'http://127.0.0.1:8000' } as any;
    store.run = { preset_id: 'p1', label: 'Qwen', command_line: 'vllm serve' } as any;
    render(Dashboard);
    const hint = await waitFor(() => screen.getByTestId('update-hint'));
    expect(hint.textContent).toContain('0.35.0');
    expect(screen.queryByRole('dialog')).toBeNull();
    // andere Engine betroffen: kein Hinweis
    store.updates = [update({ installation_id: 'e1' })];
    await waitFor(() => expect(screen.queryByTestId('update-hint')).toBeNull());
  });

  it('ENG-020/AK4: außerhalb des Produkts installiert – statt Aktualisieren der Hinweis, selbst zu aktualisieren', async () => {
    store.updates = updates;
    render(Engines);
    const external = card('Selbst installiert');
    expect(within(external).queryByRole('button', { name: /Aktualisieren/ })).toBeNull();
    expect(external.textContent).toContain('aktualisierst du selbst');
    expect(within(card('vLLM (ROCm)')).getByRole('button', { name: 'Aktualisieren' })).toBeTruthy();
  });
});

describe('Zustimmung zur selbsttätigen Suche', () => {
  it('ENG-019/AK2: genau eine Frage mit den Stellen, die abgefragt würden; die Antwort wird gespeichert', async () => {
    render(Engines);
    const ask = await waitFor(() => screen.getByTestId('update-consent'));
    await waitFor(() => expect(ask.textContent).toContain('wheels.vllm.ai/rocm'));
    expect(ask.textContent).toContain('hub.docker.com');
    await fireEvent.click(within(ask).getByRole('button', { name: 'Nein' }));
    await waitFor(() => expect(called('settings.set')[0]?.params).toEqual({ key: 'update_search', value: 'denied' }));
    await waitFor(() => expect(screen.queryByTestId('update-consent')).toBeNull());
    expect(called('engines.updates.auto').length).toBe(0);
  });

  it('ENG-019/AK3: ohne Zustimmung sucht die Oberfläche beim Öffnen nicht', async () => {
    updateSearch = 'unasked';
    store.start();
    await waitFor(() => expect(store.loaded).toBe(true));
    await waitFor(() => expect(called('engines.updates.list').length).toBeGreaterThan(0));
    expect(called('engines.updates.auto').length).toBe(0);
    expect(called('engines.updates.check').length).toBe(0);
  });

  it('ENG-019/AK4: mit Zustimmung fragt die Oberfläche beim Öffnen den Dienst, der höchstens einmal in 24 h sucht', async () => {
    updateSearch = 'allowed';
    store.start();
    await waitFor(() => expect(called('engines.updates.auto').length).toBe(1));
    await waitFor(() => expect(store.updates.length).toBe(2));
  });

  it('ENG-019/AK6: in den Einstellungen sichtbar und umstellbar', async () => {
    updateSearch = 'allowed';
    render(Settings);
    const box = (await waitFor(() => screen.getByLabelText('Beim Öffnen selbsttätig nach Engine-Updates suchen'))) as HTMLInputElement;
    expect(box.checked).toBe(true);
    await fireEvent.click(box);
    await waitFor(() => expect(called('settings.set')[0]?.params).toEqual({ key: 'update_search', value: 'denied' }));
  });
});

describe('Vorversion und Version', () => {
  it('ENG-021/AK1, AK2, AK5: Vorversion mit Platzbedarf; zurückgehen und entfernen', async () => {
    store.updates = updates;
    render(Engines);
    const c = card('vLLM (ROCm)');
    const prev = within(c).getByTestId('previous');
    expect(prev.textContent).toContain('0.33.1');
    expect(prev.textContent).toContain('5,8 GB');
    await fireEvent.click(within(prev).getByRole('button', { name: 'Zurück zu Version 0.33.1' }));
    await waitFor(() => expect(called('engines.rollback')[0]?.params).toEqual({ id: 'm1' }));
    await fireEvent.click(within(prev).getByRole('button', { name: 'Vorversion entfernen' }));
    await waitFor(() => expect(called('engines.previous.remove')[0]?.params).toEqual({ id: 'm1' }));
  });

  it('ENG-022/AK1, AK2: Aktualisieren ohne Angabe bezieht die neueste, mit Angabe genau diese', async () => {
    store.updates = updates;
    render(Engines);
    const c = card('vLLM (ROCm)');
    await fireEvent.click(within(c).getByRole('button', { name: 'Aktualisieren' }));
    await waitFor(() => expect(called('engines.upgrade')[0]?.params).toEqual({ id: 'm1' }));
    await fireEvent.input(within(c).getByLabelText('Version'), { target: { value: '0.34.1' } });
    await fireEvent.click(within(c).getByRole('button', { name: 'Aktualisieren' }));
    await waitFor(() => expect(called('engines.upgrade')[1]?.params).toEqual({ id: 'm1', version: '0.34.1' }));
  });

  it('ENG-022/AK3: ohne Versionsangabe im Rezept keine Wahl', async () => {
    store.updates = [update({ version_selectable: false })];
    render(Engines);
    expect(within(card('vLLM (ROCm)')).queryByLabelText('Version')).toBeNull();
  });
});

describe('Bezug mit Version und Eingaben; Radiance', () => {
  it('ENG-023/AK1: Radiance steht mit seinen Varianten zum Bezug bereit', async () => {
    render(Engines);
    const offer = await waitFor(() => screen.getByTestId('offer-radiance'));
    expect(offer.textContent).toContain('Vorgebaut (aus dem Image)');
    expect(offer.textContent).toContain('Aus dem Quellcode');
  });

  it('ENG-016/AK1, ENG-022/AK2: erkannte GPU-Familie und Version vor dem Bezug; beides geht in Vorschau und Bezug', async () => {
    render(Engines);
    const offer = await waitFor(() => screen.getByTestId('offer-radiance'));
    await fireEvent.click(within(offer).getAllByRole('button', { name: 'Beziehen …' })[1]);
    const dialog = await waitFor(() => screen.getByRole('dialog'));
    const gpu = (await waitFor(() => within(dialog).getByLabelText('GPU-Familie'))) as HTMLInputElement;
    expect(gpu.value).toBe('gfx1201');
    expect(dialog.textContent).toContain('erkannt: gfx1201');
    await fireEvent.input(gpu, { target: { value: 'gfx1151' } });
    await fireEvent.input(within(dialog).getByLabelText('Version'), { target: { value: '2.6.0' } });
    await waitFor(() => expect(dialog.textContent).toContain('cmake -DRAD_GPU_TARGETS=gfx1151 v2.6.0'));
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Bezug starten' }));
    await waitFor(() =>
      expect(called('engines.install')[0]?.params).toEqual({ kind: 'radiance', variant: 'quellcode', version: '2.6.0', inputs: { gpu: 'gfx1151' } }),
    );
  });

  it('ENG-022/AK3: sieht das Rezept keine Version vor, bietet der Dialog keine Wahl', async () => {
    previewSelectable = false;
    render(Engines);
    const offer = await waitFor(() => screen.getByTestId('offer-radiance'));
    await fireEvent.click(within(offer).getAllByRole('button', { name: 'Beziehen …' })[0]);
    const dialog = await waitFor(() => screen.getByRole('dialog'));
    await waitFor(() => expect(dialog.textContent).toContain('Bauen'));
    expect(within(dialog).queryByLabelText('Version')).toBeNull();
  });
});

describe('Aktualisieren aus dem laufenden Betrieb', () => {
  function running() {
    store.updates = updates;
    store.state = { state: 'ready', pid: 1, started_at_ms: 0, endpoint_url: 'http://127.0.0.1:8000' } as any;
    store.run = { preset_id: 'p1', label: 'Qwen', command_line: 'vllm serve' } as any;
  }

  it('ENG-024/AK1: läuft ein Server der Installation, wird Beenden und Aktualisieren angeboten; ohne Annahme geschieht nichts', async () => {
    running();
    render(Engines);
    const c = card('vLLM (ROCm)');
    await fireEvent.click(within(c).getByRole('button', { name: 'Aktualisieren' }));
    const offer = await waitFor(() => within(c).getByTestId('stop-offer'));
    expect(called('engines.upgrade').length).toBe(0);
    await fireEvent.click(within(offer).getByRole('button', { name: 'Abbrechen' }));
    expect(within(c).queryByTestId('stop-offer')).toBeNull();
    expect(called('engines.upgrade').length).toBe(0);
    await fireEvent.click(within(c).getByRole('button', { name: 'Aktualisieren' }));
    await fireEvent.click(within(c).getByRole('button', { name: 'Server beenden und aktualisieren' }));
    await waitFor(() => expect(called('engines.upgrade')[0]?.params).toEqual({ id: 'm1', stop_server: true }));
  });

  it('ENG-024/AK2, AK3: nach der Aktualisierung Schemaänderungen, betroffene Presets und das Angebot des Smoke-Tests; kein Neustart', async () => {
    store.lastUpgrade = 'm1';
    render(Engines);
    const result = await waitFor(() => screen.getByTestId('upgrade-result'));
    await waitFor(() => expect(result.textContent).toContain('0.34.0 → 0.35.0'));
    expect(result.textContent).toContain('--neu-flag');
    expect(result.textContent).toContain('--alt-flag');
    await waitFor(() => expect(result.textContent).toContain('Qwen schnell'));
    expect(within(result).getByRole('button', { name: 'Preset starten und Smoke-Test' })).toBeTruthy();
    expect(called('server.start').length).toBe(0);
  });
});
