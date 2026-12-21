// @vitest-environment jsdom
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { EngineInstallation, JobView, RecipeDoc } from '../lib/types';
import { installBackend, RpcFailure } from '../test/backend';
import { expectDepthOnlyOnControls } from '../test/depth';

const recipe: RecipeDoc = {
  kind: 'vllm',
  title: 'vLLM',
  text: 'format = 1\nengine = "vllm"\n',
  customized: false,
  has_template: true,
  error: null,
  recipe: {
    format: 1,
    engine: 'vllm',
    title: 'vLLM',
    prerequisites: [
      { id: 'uv', title: 'uv', check: ['uv', '--version'], hints: { default: 'curl … | sh' }, needed_for: ['install'] },
    ],
    variants: [
      {
        id: 'rocm',
        title: 'AMD (ROCm)',
        description: 'Für AMD-GPUs',
        source: 'wheels.vllm.ai/rocm',
        program: '{dir}/venv/bin/vllm',
        env: {},
        default_env: {},
        steps: [{ title: 'Umgebung anlegen', run: ['uv', 'venv', '{dir}/venv'] }],
        update_steps: [],
        latest: {
          run: ['curl', '-fsSL', 'https://wheels.vllm.ai/rocm/vllm'],
          extract: { regex: 'vllm-([0-9.]+)' },
          source: 'Paketindex von vLLM für ROCm',
          changes: 'https://github.com/vllm-project/vllm/releases',
        },
        inputs: [{ id: 'rocm', title: 'ROCm-Version', help: '', detect: [], default: 'rocm101' }],
      },
      {
        id: 'cpu',
        title: 'Nur CPU',
        description: '',
        source: 'pypi.org',
        program: '{dir}/venv/bin/vllm',
        env: {},
        default_env: {},
        steps: [{ title: 'Umgebung anlegen', run: ['uv', 'venv', '{dir}/venv'] }],
        update_steps: [],
        latest: null,
        inputs: [],
      },
    ],
  },
};

let uvPresent = true;
let previewChecks: Array<Record<string, unknown>> = [];
const backend = installBackend((method, params: { text?: string; variant?: string }) => {
  switch (method) {
    case 'presets.list':
      return { groups: [], errors: [] };
    case 'engines.list':
      return engines;
    case 'models.list':
      return [];
    case 'recipes.list':
      return [recipe];
    case 'recipes.get':
      return recipe;
    case 'recipes.save':
      if (params.text?.includes('kaputt')) {
        throw new RpcFailure({ kind: 'bad_request', message: 'Rezept ist ungültig: Variante "rocm": keine Schritte' });
      }
      return { ...recipe, text: params.text ?? '', customized: true };
    case 'recipes.reset':
      return recipe;
    case 'recipes.duplicate_variant':
      return { ...recipe, customized: true };
    case 'engines.install.preview':
      return {
        customized: true,
        checks: previewChecks,
        prerequisites: [
          {
            id: 'uv',
            title: 'uv',
            status: uvPresent ? 'present' : 'missing',
            found: uvPresent ? '0.9.0' : null,
            required: null,
            hint: uvPresent ? null : 'curl -LsSf https://astral.sh/uv/install.sh | sh',
          },
        ],
        plan: {
          engine: 'vllm',
          variant: params.variant,
          variant_title: 'AMD (ROCm)',
          source: 'Paketindex von vLLM für ROCm (wheels.vllm.ai/rocm)',
          dir: '/daten/engines/vllm-rocm-…',
          program: '/daten/engines/vllm-rocm-…/venv/bin/vllm',
          default_env: {},
          steps: [
            {
              title: 'Umgebung anlegen',
              program: 'uv',
              args: [],
              env: {},
              line: 'uv venv --python 3.14 /daten/engines/vllm-rocm-…/venv',
            },
          ],
        },
      };
    default:
      return null;
  }
});

const engines: EngineInstallation[] = [
  {
    id: 'm1',
    name: 'vLLM (AMD (ROCm))',
    kind: 'vllm',
    program: '/daten/engines/vllm-rocm-1/venv/bin/vllm',
    detected_version: '0.34.0',
    fingerprint: 'f',
    default_env: {},
    origin: { kind: 'managed', dir: '/daten/engines/vllm-rocm-1', variant: 'rocm', inputs: {} },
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

// Die Terminalansicht misst ihre Höhe; jsdom kennt ResizeObserver nicht.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

const { store } = await import('../lib/store.svelte');
const { default: Engines } = await import('./Engines.svelte');

const job = (state: JobView['state']): JobView => ({
  id: 'j1',
  kind: 'install',
  engine: 'vllm',
  variant: 'rocm',
  title: 'vLLM – AMD (ROCm)',
  state,
});

beforeEach(() => {
  backend.reset();
  uvPresent = true;
  previewChecks = [];
  store.engines = engines;
  store.job = null;
});

const called = (method: string) => backend.calls.filter((c) => c.method === method);

describe('Engines beziehen', () => {
  it('ENG-014/AK1: beziehbare Engines mit Varianten und die registrierten Installationen', async () => {
    render(Engines);
    const offer = await waitFor(() => screen.getByTestId('offer-vllm'));
    expect(offer.textContent).toContain('AMD (ROCm)');
    expect(offer.textContent).toContain('Nur CPU');
    expect(screen.getByDisplayValue('vLLM (AMD (ROCm))')).toBeTruthy();
    expect(screen.getByDisplayValue('Selbst installiert')).toBeTruthy();
  });

  it('ENG-017/AK5, ENG-014/AK2: Vorschau zeigt die Schritte wie ausgeführt; fehlt eine Voraussetzung, startet nichts', async () => {
    uvPresent = false;
    render(Engines);
    const offer = await waitFor(() => screen.getByTestId('offer-vllm'));
    await fireEvent.click(within(offer).getAllByRole('button', { name: 'Installieren …' })[0]);
    const dialog = await waitFor(() => screen.getByRole('dialog'));
    await waitFor(() => expect(dialog.textContent).toContain('uv venv --python 3.14 /daten/engines/vllm-rocm-…/venv'));
    expect(dialog.textContent).toContain('vom Benutzer angepasst');
    // DIST-005/AK5: vor dem Bezug steht die Quelle
    expect(screen.getByTestId('install-source').textContent).toContain('wheels.vllm.ai/rocm');
    expect(dialog.textContent).toContain('fehlt');
    expect(dialog.textContent).toContain('astral.sh/uv/install.sh');
    expect((within(dialog).getByRole('button', { name: 'Installieren' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('ENG-014/AK2, ENG-032/AK3, E-044: InstallDialog sperrt Docker Desktop und bietet den Wechsel-Knopf an', async () => {
    uvPresent = true;
    previewChecks = [
      {
        area: 'Rechner',
        title: 'Docker',
        status: 'error',
        detail: 'Version 29.9.2 · Docker Desktop: virtuelle Maschine ohne die Gerätedateien des Rechners',
        remedy: 'Docker Engine der Distribution verwenden (etwa `docker context use default`).',
        fix: {
          engine: 'rechner',
          prereq: 'docker-engine',
          label: 'Zur Docker Engine wechseln',
          command: 'docker --context default version && docker context use default',
        },
      },
    ];
    render(Engines);
    const offer = await waitFor(() => screen.getByTestId('offer-vllm'));
    await fireEvent.click(within(offer).getAllByRole('button', { name: 'Installieren …' })[0]);
    const dialog = await waitFor(() => screen.getByRole('dialog'));
    await waitFor(() => expect(within(dialog).getByRole('button', { name: 'Zur Docker Engine wechseln' })).toBeTruthy());
    expect((within(dialog).getByRole('button', { name: 'Installieren' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('UI-010/AK4: ausgeführte Befehle sind eingeklappt und stehen nicht vor dem Knopf', async () => {
    uvPresent = true;
    render(Engines);
    const offer = await waitFor(() => screen.getByTestId('offer-vllm'));
    await fireEvent.click(within(offer).getAllByRole('button', { name: 'Installieren …' })[0]);
    const dialog = await waitFor(() => screen.getByRole('dialog'));
    const command = await waitFor(() => within(dialog).getByText(/uv venv --python 3\.14/));
    const details = command.closest('details');
    expect(details).not.toBeNull();
    expect(details!.open).toBe(false);
    expect(details!.querySelector('summary')?.textContent).toMatch(/Befehle? anzeigen/);
  });

  it('ENG-014/AK3: Ausgabe des Bezugs wie im Terminal, Abbruch möglich', async () => {
    store.start();
    render(Engines);
    await waitFor(() => expect(store.connected).toBe(true));
    await backend.emit({ kind: 'job', job: job({ state: 'running', step: 1, step_count: 2, step_title: 'Umgebung anlegen' }) });
    await backend.emit({ kind: 'job_output', text: '\x1b[36mResolved 42 packages\x1b[0m\r\n' });
    const panel = await waitFor(() => screen.getByTestId('job'));
    await waitFor(() => expect(panel.textContent).toContain('Resolved 42 packages'));
    expect(panel.textContent).toContain('Schritt 1 von 2: Umgebung anlegen');
    await fireEvent.click(within(panel).getByRole('button', { name: 'Abbrechen' }));
    await waitFor(() => expect(called('jobs.cancel').length).toBe(1));
    await backend.emit({ kind: 'job', job: job({ state: 'cancelled' }) });
    await waitFor(() => expect(panel.textContent).toContain('keine halbe Installation'));
  });

  it('ENG-014/AK7: ein gescheiterter Schritt wird benannt, Eintragen bleibt möglich', async () => {
    store.start();
    render(Engines);
    await waitFor(() => expect(store.connected).toBe(true));
    await backend.emit({ kind: 'job', job: job({ state: 'failed', message: 'Schritt 2 „vLLM installieren“ endete mit Exit-Code 1' }) });
    const panel = await waitFor(() => screen.getByTestId('job'));
    expect(panel.textContent).toContain('Exit-Code 1');
    expect(panel.textContent).toContain('über ihren Pfad eintragen');
    expect(screen.getByRole('button', { name: 'Eintragen' })).toBeTruthy();
  });

  it('ENG-028/AK1: Container-Bezug zeigt Fortschrittsbalken, Schichten, Erfolg und Fehler im JobPanel', async () => {
    store.start();
    store.downloads = [];
    render(Engines);
    await waitFor(() => expect(store.connected).toBe(true));

    await backend.emit({
      kind: 'download',
      job: {
        id: 'dl-llama',
        entry: 'engine:llamacpp/vulkan',
        title: 'llama.cpp – In Docker, mit Vulkan (Image)',
        state: 'running',
        layers_done: 3,
        layers_total: 8,
        message: 'Downloading layer 4',
        command: 'docker pull ghcr.io/ggml-org/llama.cpp:server-vulkan-v1.2.0',
        target: 'Container-Laufzeit docker',
      },
    });
    const card = await waitFor(() => screen.getByTestId('engine-download-dl-llama'));
    expect(card.textContent).toContain('llama.cpp – In Docker, mit Vulkan (Image)');
    expect(card.textContent).toContain('3 von 8 Schichten');
    expect(card.querySelector('progress')).toBeTruthy();
    expect(within(card).getByRole('button', { name: 'Abbrechen' })).toBeTruthy();

    await backend.emit({
      kind: 'download',
      job: {
        id: 'dl-llama',
        entry: 'engine:llamacpp/vulkan',
        title: 'llama.cpp – In Docker, mit Vulkan (Image)',
        state: 'failed',
        message: 'docker endete mit Exit-Code 1: manifest unknown',
        command: 'docker pull ghcr.io/ggml-org/llama.cpp:server-vulkan-v1.2.0',
        target: 'Container-Laufzeit docker',
      },
    });
    await waitFor(() => expect(card.textContent).toContain('Gescheitert: docker endete mit Exit-Code 1: manifest unknown'));
    await fireEvent.click(within(card).getByRole('button', { name: 'Schließen' }));
    await waitFor(() => expect(screen.queryByTestId('engine-download-dl-llama')).toBeNull());
  });

  it('ENG-008/AK1: Aktualisieren nur für über die App bezogene Installationen', async () => {
    render(Engines);
    const buttons = await waitFor(() => screen.getAllByRole('button', { name: 'Aktualisieren' }));
    expect(buttons.length).toBe(1);
    await fireEvent.click(buttons[0]);
    await waitFor(() => expect(called('engines.upgrade')[0]?.params).toEqual({ id: 'm1' }));
  });
});

describe('Rezepte bearbeiten', () => {
  async function openEditor() {
    render(Engines);
    const offer = await waitFor(() => screen.getByTestId('offer-vllm'));
    await fireEvent.click(within(offer).getByRole('button', { name: 'Rezept bearbeiten' }));
    return waitFor(() => screen.getByTestId('recipe-vllm'));
  }

  it('ENG-017/AK1: Varianten, Voraussetzungen mit Hinweisen und Schritte sichtbar', async () => {
    const editor = await openEditor();
    expect(editor.textContent).toContain('AMD (ROCm)');
    expect(editor.textContent).toContain('uv venv {dir}/venv');
    expect(editor.textContent).toContain('Hinweis: curl … | sh');
    expect(editor.textContent).toContain('für Installation');
  });

  it('ENG-018/AK5, ENG-018/AK4: die Abfrage der neuesten Version ist je Variante sichtbar; ohne Angaben steht, dass nicht gesucht wird', async () => {
    const editor = await openEditor();
    expect(editor.textContent).toContain('curl -fsSL https://wheels.vllm.ai/rocm/vllm');
    expect(editor.textContent).toContain('vllm-([0-9.]+)');
    expect(editor.textContent).toContain('Paketindex von vLLM für ROCm');
    expect(editor.textContent).toContain('https://github.com/vllm-project/vllm/releases');
    expect(editor.textContent).toContain('ROCm-Version');
    expect(editor.textContent).toContain('keine Abfrage der neuesten Version');
  });

  it('ENG-017/AK4: ein ungültiges Rezept wird nicht gespeichert, die Stelle steht in der Meldung', async () => {
    const editor = await openEditor();
    const area = within(editor).getByRole('textbox');
    await fireEvent.input(area, { target: { value: 'kaputt' } });
    await fireEvent.click(within(editor).getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(screen.getByTestId('recipe-error').textContent).toContain('Variante "rocm": keine Schritte'));
    expect((area as HTMLTextAreaElement).value).toBe('kaputt');
  });

  it('ENG-017/AK2, AK3: speichern, Variante duplizieren und auf die Vorlage zurücksetzen', async () => {
    const editor = await openEditor();
    const area = within(editor).getByRole('textbox');
    await fireEvent.input(area, { target: { value: 'format = 1\n# geändert' } });
    await fireEvent.click(within(editor).getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(called('recipes.save').length).toBe(1));
    await waitFor(() => expect(editor.textContent).toContain('vom Benutzer angepasst'));

    window.prompt = vi.fn(() => 'rocm-nightly');
    await fireEvent.click(within(editor).getAllByRole('button', { name: 'Duplizieren' })[0]);
    await waitFor(() => expect(called('recipes.duplicate_variant')[0]?.params).toEqual({ kind: 'vllm', variant: 'rocm', id: 'rocm-nightly' }));

    window.confirm = vi.fn(() => true);
    await fireEvent.click(await waitFor(() => within(editor).getByRole('button', { name: 'Auf mitgelieferte Fassung zurücksetzen' })));
    await waitFor(() => expect(called('recipes.reset').length).toBe(1));
  });
});

describe('Gestaltung', () => {
  it('UI-002/AK3, UI-003/AK4: Liste flach, Bezug als schwebender Dialog, Ausgabe im Terminalgrund', async () => {
    render(Engines);
    const offer = await waitFor(() => screen.getByTestId('offer-vllm'));
    expectDepthOnlyOnControls();
    await fireEvent.click(within(offer).getAllByRole('button', { name: 'Installieren …' })[0]);
    const dialog = await waitFor(() => screen.getByRole('dialog'));
    expect(dialog.classList.contains('float')).toBe(true);
    await waitFor(() => expect(dialog.textContent).toContain('uv venv'));
    expectDepthOnlyOnControls();
  });

  it('UI-002/AK3, UI-003/AK4: Fortschritt eines Bezugs flach, Ausgabe in --well', async () => {
    store.start();
    render(Engines);
    await waitFor(() => expect(store.connected).toBe(true));
    await backend.emit({ kind: 'job', job: job({ state: 'running', step: 1, step_count: 2, step_title: 'Umgebung anlegen' }) });
    const panel = await waitFor(() => screen.getByTestId('job'));
    expect(panel.querySelector('.well')).toBeTruthy();
    expectDepthOnlyOnControls();
  });
});
