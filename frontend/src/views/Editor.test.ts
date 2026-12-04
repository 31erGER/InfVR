// @vitest-environment jsdom
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ServerPreset } from '../lib/types';

vi.mock('../lib/transport', () => ({
  transport: {
    subscribe: () => () => {},
    invoke: async (method: string, params: { preset: ServerPreset }) => {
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
        case 'command.preview': {
          const line = `engine serve m --port ${String(params.preset.settings.values['--port'])}`;
          return { line, segments: [{ kind: 'program', text: line }], config_file: null, endpoint_url: '' };
        }
        case 'presets.check':
          return [];
        default:
          return null;
      }
    },
  },
}));

const { store } = await import('../lib/store.svelte');
const { default: Editor } = await import('./Editor.svelte');

const preset: ServerPreset = {
  id: 'p1',
  name: 'Mein Preset',
  engine_id: 'e1',
  settings: { model_ref: 'm', values: { '--port': 8001 }, env: {}, raw_extra: [] },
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
