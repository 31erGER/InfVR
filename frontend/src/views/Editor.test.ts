// @vitest-environment jsdom
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ServerPreset } from '../lib/types';
import { installBackend, RpcFailure } from '../test/backend';
import { expectDepthOnlyOnControls } from '../test/depth';

const previews: unknown[] = [];
// Engine mit Konfigurationsdatei (FLAG-010/AK5)
let configEngine = false;
const parses: unknown[] = [];

installBackend((method: string, params: { preset: ServerPreset }) => {
      switch (method) {
        case 'config.parse': {
          parses.push(params);
          const p = params as unknown as { text: string; settings: ServerPreset['settings'] };
          const m = /port: (\d+)/.exec(p.text);
          if (p.text.includes('prot:')) {
            throw new RpcFailure({ kind: 'bad_request', message: 'Zeile 2: server.prot ist dem Schema unbekannt' });
          }
          return { ...p.settings, values: { '--port': Number(m?.[1]) } };
        }
        case 'engines.schema':
          return {
            schema: {
              source: 'introspection',
              sections: [
                {
                  key: '',
                  repeatable: false,
                  params: [
                    { name: '--port', aliases: [], value_type: { kind: 'integer' }, default: 8000, help: 'Port.', deprecated: false },
                    { name: '--host', aliases: [], value_type: { kind: 'string' }, default: null, help: 'Host.', deprecated: false },
                  ],
                },
              ],
            },
            from_cache: true,
            version: '1.0.0',
            changes: null,
            grouping: {
              warnings: [],
              groups: [
                {
                  id: 'essential',
                  title: 'Wesentliches',
                  hint: '',
                  params: [
                    { key: '--port', section: '', name: '--port', priority: 1, basic: true, is_new: false },
                    { key: '--host', section: '', name: '--host', priority: 2, basic: true, is_new: false },
                  ],
                },
              ],
            },
          };
        case 'catalog.list':
          return {
            items: [
              catalogItem('fuer-andere', 'nur/fuer-andere', false),
              catalogItem('Qwen3-8B', 'Qwen/Qwen3-8B', true),
              { ...catalogItem('weg', '/modelle/weg', true), state: 'missing' },
            ],
            sources: [],
            scan: { running: false, visited: 0, found: 0, current: null, skipped: [], finished_at: null, cancelled: false },
            file_error: null,
            total_bytes: 0,
            hidden: [],
            formats: [],
          };
        case 'command.preview': {
          previews.push(params);
          const reveal = (params as unknown as { reveal?: boolean }).reveal;
          const line = reveal
            ? 'engine serve m --api-key sk-echt'
            : `engine serve m --port ${String(params.preset.settings.values['--port'])}`;
          const config_file = configEngine ? `server:\n  port: ${String(params.preset.settings.values['--port'])}\n` : null;
          return { line, segments: [{ kind: 'program', text: line }], config_file, endpoint_url: '' };
        }
        case 'presets.check':
          return [];
        case 'vram.estimate':
          return {
            reason: null,
            estimate: {
              weights_bytes: 40e9, kv_cache_bytes: 8e9, overhead_bytes: 1.5e9, total_bytes: 49.5e9,
              kv_bytes_per_token: 131072, max_model_len: 65536, weights_source: 'config',
              budget_bytes: 32e9, kv_capacity_tokens: 0, rating: 'too_large', notes: [],
            },
          };
        default:
          return null;
      }
});

function catalogItem(name: string, ref: string, usable: boolean) {
  const location = ref.startsWith('/') ? { kind: 'path', path: ref } : { kind: 'hub_id', id: ref };
  return {
    name,
    entry: { id: `id-${name}`, location, origin: { kind: 'manual' }, tags: [], added_at: '' },
    state: 'present',
    facts: { formats: ['hf-ordner'], size_bytes: 5e9, architecture: null, max_context: 40960, dtype: null, quantization: null, weight_files: 1, modified: null, fingerprint: '', problems: [] },
    source: 'Hugging-Face-Cache',
    engines: [{ engine_id: 'e1', name: 'Mock', kind: 'mock', usable }],
    preset_count: 0,
    last_used: null,
    running: false,
  };
}

const { store } = await import('../lib/store.svelte');
const { default: Editor } = await import('./Editor.svelte');

const preset: ServerPreset = {
  id: 'p1',
  name: 'Mein Template',
  engine_id: 'e1',
  settings: { model_ref: 'm', values: { '--port': 8001 }, env: {}, raw_extra: [], secret_env: {} },
  schema_version_snapshot: '1.0.0',
  updated_at: '',
};

beforeEach(() => {
  store.engines = [
    { id: 'e1', name: 'Mock', kind: 'mock', program: '/x', detected_version: '1.0.0', fingerprint: 'f', default_env: {}, origin: { kind: 'external' } },
  ];
  store.presets = [{ model: 'm', entry: null, presets: [structuredClone(preset)] }];
  store.selectedPresetId = 'p1';
  store.state = { state: 'idle' };
  store.run = null;
  configEngine = false;
  parses.length = 0;
});

describe('Parameter-Editor', () => {
  it('CMD-003/AK1: Bedienelemente und Vorschau zeigen die Werte des Templates', async () => {
    render(Editor);
    await waitFor(() => expect(screen.getByDisplayValue('8001')).toBeTruthy());
    await waitFor(() => expect(screen.getAllByText('engine serve m --port 8001').length).toBeGreaterThan(0));
  });

  it('FLAG-006/AK1: eine Änderung aktualisiert die Vorschau ohne weitere Aktion', async () => {
    render(Editor);
    const input = await waitFor(() => screen.getByDisplayValue('8001'));
    await fireEvent.input(input, { target: { value: '9002' } });
    await fireEvent.change(input);
    await waitFor(() => expect(screen.getAllByText('engine serve m --port 9002').length).toBeGreaterThan(0));
    expect(screen.getByText('ungespeichert')).toBeTruthy();
  });

  it('PROC-006/AK1: geänderte Parameter eines laufenden Servers gelten erst nach Neustart', async () => {
    store.state = { state: 'ready', pid: 1, started_at_ms: 0, endpoint_url: 'http://127.0.0.1:8001' };
    store.run = {
      label: 'Mein Template',
      command_line: '',
      segments: [],
      endpoint_url: '',
      stop_grace_ms: 10000,
      config_file: null,
      settings: structuredClone(preset.settings),
      preset_id: 'p1',
      session_log: null,
    };
    render(Editor);
    const input = await waitFor(() => screen.getByDisplayValue('8001'));
    expect(screen.queryByText(/erst nach einem Neustart/)).toBeNull();
    await fireEvent.input(input, { target: { value: '9003' } });
    await fireEvent.change(input);
    await waitFor(() => expect(screen.getByText(/erst nach einem Neustart/)).toBeTruthy());
  });
});

describe('Konfigurationsdatei bearbeiten', () => {
  it('FLAG-010/AK1, AK5: der bearbeitete Text der Datei geht in die Bedienelemente', async () => {
    configEngine = true;
    render(Editor);
    const area = (await waitFor(() => screen.getByLabelText('Konfigurationsdatei'))) as HTMLTextAreaElement;
    await waitFor(() => expect(area.value).toBe('server:\n  port: 8001\n'));
    await fireEvent.focus(area);
    await fireEvent.input(area, { target: { value: 'server:\n  port: 8124\n' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Datei in Bedienelemente übernehmen' }));
    await waitFor(() => expect(screen.getByDisplayValue('8124')).toBeTruthy());
    expect(parses[0]).toEqual({ engine_id: 'e1', text: 'server:\n  port: 8124\n', settings: preset.settings });
  });

  it('FLAG-010/AK3, AK5: ein ungültiger Text ändert nichts, die Meldung nennt die Zeile', async () => {
    configEngine = true;
    render(Editor);
    const area = (await waitFor(() => screen.getByLabelText('Konfigurationsdatei'))) as HTMLTextAreaElement;
    await waitFor(() => expect(area.value).toContain('port: 8001'));
    await fireEvent.focus(area);
    await fireEvent.input(area, { target: { value: 'server:\n  prot: 1\n' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Datei in Bedienelemente übernehmen' }));
    await waitFor(() => expect(screen.getByTestId('config-error').textContent).toContain('Zeile 2'));
    expect(screen.getByDisplayValue('8001')).toBeTruthy();
    expect(area.value).toBe('server:\n  prot: 1\n');
  });
});

describe('Phase 3 im Editor', () => {
  it('FLAG-011/AK2: Kopieren mit geheimen Werten nur nach ausdrücklicher Bestätigung', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    render(Editor);
    const button = await waitFor(() => screen.getByText('Mit geheimen Werten kopieren'));
    window.confirm = vi.fn(() => false);
    await fireEvent.click(button);
    expect(writeText).not.toHaveBeenCalled();
    window.confirm = vi.fn(() => true);
    await fireEvent.click(button);
    await waitFor(() => expect(writeText).toHaveBeenCalledWith('engine serve m --api-key sk-echt'));
  });

  it('FLAG-007/AK3, MDL-001/AK2, MDL-011/AK1, MDL-008/AK2: Modelle aus dem Katalog, verwendbare vorn; die Wahl setzt Modellangabe und Zuordnung', async () => {
    store.catalog = null;
    store.presets = [{ model: 'm', entry: null, presets: [{ ...structuredClone(preset), settings: { ...preset.settings, model_ref: null } }] }];
    render(Editor);
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Modell wählen' })));
    const options = await waitFor(() => within(screen.getByRole('listbox', { name: 'Modelle aus dem Katalog' })).getAllByRole('option'));
    expect(options[0].textContent).toContain('Qwen3-8B');
    expect(options[0].textContent).toContain('40.960 Tok.');
    expect(options.find((o) => o.textContent?.includes('fuer-andere'))?.textContent).toContain('nicht verwendbar');
    await fireEvent.click(options[0]);
    await waitFor(() => expect(screen.getByRole('button', { name: 'Modell wählen' }).textContent).toContain('Qwen3-8B'));
    expect(screen.getByText('ungespeichert')).toBeTruthy();
    // Die Vorschau erhält Modellangabe und Zuordnung (Bezeichner aus dem Cache, MDL-005/AK3)
    await waitFor(() => {
      const last = previews.at(-1) as { preset: ServerPreset };
      expect(last.preset.settings.model_ref).toBe('Qwen/Qwen3-8B');
      expect(last.preset.settings.model_entry).toBe('id-Qwen3-8B');
    });
  });

  it('MDL-008/AK3: ein nicht verwendbarer Eintrag ist nach einer Warnung wählbar', async () => {
    render(Editor);
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Modell wählen' })));
    const other = (await waitFor(() => within(screen.getByRole('listbox', { name: 'Modelle aus dem Katalog' })).getAllByRole('option'))).find((o) => o.textContent?.includes('fuer-andere'))!;
    window.confirm = vi.fn(() => false);
    await fireEvent.click(other);
    expect(window.confirm).toHaveBeenCalled();
    expect(screen.getByRole('button', { name: 'Modell wählen' }).textContent).not.toContain('fuer-andere');
    window.confirm = vi.fn(() => true);
    await fireEvent.click(other);
    await waitFor(() => expect(screen.getByRole('button', { name: 'Modell wählen' }).textContent).toContain('fuer-andere'));
  });

  it('MDL-011/AK3: freie Eingabe eines Pfads bleibt möglich und hebt die Zuordnung auf', async () => {
    render(Editor);
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Modell wählen' })));
    await fireEvent.input(screen.getByLabelText('Modell suchen'), { target: { value: '/eigene/modelle/x' } });
    await fireEvent.click(within(screen.getByRole('listbox', { name: 'Modelle aus dem Katalog' })).getByRole('option', { name: /Freie Eingabe übernehmen/ }));
    await waitFor(() => {
      const last = previews.at(-1) as { preset: ServerPreset };
      expect(last.preset.settings.model_ref).toBe('/eigene/modelle/x');
      expect(last.preset.settings.model_entry).toBeUndefined();
    });
  });

  it('MDL-013/AK4: fehlt das Modell des Eintrags, warnt der Editor und bietet das Neuzuweisen an', async () => {
    store.catalog = null;
    store.presets = [{ model: 'm', entry: 'id-weg', presets: [{ ...structuredClone(preset), settings: { ...preset.settings, model_ref: '/modelle/weg', model_entry: 'id-weg' } }] }];
    render(Editor);
    const warning = await waitFor(() => screen.getByTestId('model-missing'));
    expect(warning.textContent).toContain('nicht gefunden');
    await fireEvent.click(within(warning).getByRole('button', { name: 'Pfad neu zuweisen' }));
    expect(store.navigate).toEqual({ tab: 'models', entry: 'id-weg' });
  });
});

describe('VRAM-Schätzung im Editor', () => {
  it('RES-004/AK6: die Warnung „voraussichtlich zu groß“ verhindert den Start nicht', async () => {
    render(Editor);
    await waitFor(() => expect(screen.getByTestId('vram-rating').textContent).toBe('voraussichtlich zu groß'));
    const start = screen.getByRole('button', { name: 'Starten' }) as HTMLButtonElement;
    expect(start.disabled).toBe(false);
  });
});

describe('Gestaltung', () => {
  it('UI-002/AK3, UI-003/AK4: Zeilen flach, nur Bedienelemente mit Tiefe; Befehlsvorschau als Ausgabe', async () => {
    render(Editor);
    await waitFor(() => expect(screen.getAllByText('engine serve m --port 8001').length).toBeGreaterThan(0));
    expect(screen.getByTestId('command-preview').classList.contains('output')).toBe(true);
    expectDepthOnlyOnControls();
  });
});
