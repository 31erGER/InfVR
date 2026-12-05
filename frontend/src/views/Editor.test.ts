// @vitest-environment jsdom
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ServerPreset } from '../lib/types';
import { installBackend } from '../test/backend';

installBackend((method: string, params: { preset: ServerPreset }) => {
      switch (method) {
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
                  params: [
                    { key: '--port', section: '', name: '--port', priority: 1, basic: true, is_new: false },
                    { key: '--host', section: '', name: '--host', priority: 2, basic: true, is_new: false },
                  ],
                },
              ],
            },
          };
        case 'models.list':
          return [
            { id: 'Qwen/Qwen3-8B', size_bytes: 5e9, location: '', source: 'huggingface', engines: ['mock'] },
            { id: 'nur/fuer-andere', size_bytes: 1e6, location: '', source: 'huggingface', engines: ['vllm'] },
          ];
        case 'command.preview': {
          const reveal = (params as unknown as { reveal?: boolean }).reveal;
          const line = reveal
            ? 'engine serve m --api-key sk-echt'
            : `engine serve m --port ${String(params.preset.settings.values['--port'])}`;
          return { line, segments: [{ kind: 'program', text: line }], config_file: null, endpoint_url: '' };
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

const { store } = await import('../lib/store.svelte');
const { default: Editor } = await import('./Editor.svelte');

const preset: ServerPreset = {
  id: 'p1',
  name: 'Mein Preset',
  engine_id: 'e1',
  settings: { model_ref: 'm', values: { '--port': 8001 }, env: {}, raw_extra: [], secret_env: {} },
  schema_version_snapshot: '1.0.0',
  updated_at: '',
};

beforeEach(() => {
  store.engines = [
    { id: 'e1', name: 'Mock', kind: 'mock', program: '/x', detected_version: '1.0.0', fingerprint: 'f', default_env: {}, origin: { kind: 'external' } },
  ];
  store.presets = [{ model: 'm', presets: [structuredClone(preset)] }];
  store.selectedPresetId = 'p1';
  store.state = { state: 'idle' };
  store.run = null;
});

describe('Parameter-Editor', () => {
  it('CMD-003/AK1: Bedienelemente und Vorschau zeigen die Werte des Presets', async () => {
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
      label: 'Mein Preset',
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

  it('FLAG-007/AK3, MDL-001/AK2: Modelle aus dem lokalen Cache sind direkt wählbar und setzen die Modellangabe', async () => {
    store.presets = [{ model: 'm', presets: [{ ...structuredClone(preset), settings: { ...preset.settings, model_ref: null } }] }];
    const { container } = render(Editor);
    await waitFor(() => expect(container.querySelectorAll('#cached-models option').length).toBe(1));
    const option = container.querySelector('#cached-models option') as HTMLOptionElement;
    expect(option.value).toBe('Qwen/Qwen3-8B');
    expect(option.textContent).toContain('5.0 GB');
    const input = container.querySelector('input[list="cached-models"]') as HTMLInputElement;
    await fireEvent.input(input, { target: { value: option.value } });
    expect(input.value).toBe('Qwen/Qwen3-8B');
    expect(screen.getByText('ungespeichert')).toBeTruthy();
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
