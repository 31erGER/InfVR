// @vitest-environment jsdom
// Ordner in Einstellungen und Templates (MDL-018, CMD-005/AK5, UI-010/AK6)
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import type { FolderCheck, Folders, PresetGroup } from '../lib/types';
import { RpcFailure, installBackend } from '../test/backend';

const start: Folders = {
  models: '/home/a/ai/models', models_chosen: true,
  engines: [{ kind: 'radiance', title: 'Radiance', path: null }, { kind: 'vllm', title: 'vLLM', path: '/home/a/hf' }],
  templates: '/konfig/presets', templates_chosen: false, templates_suggested: '/home/a/ai/templates', template_count: 2,
};
let folders: Folders;
let conflict = false;
const backend = installBackend((method, p: { key?: string; value?: unknown; path?: string }) => {
  switch (method) {
    case 'folders.get': return folders;
    case 'folders.check':
      return { path: p.path, state: 'ok', writable: true, found: 1, formats: [{ title: 'GGUF', count: 1 }], engines: [{ engine_id: 'e1', name: 'Radiance', kind: 'radiance', usable: 0, reads: [] }], incomplete: false } as FolderCheck;
    case 'settings.set':
      if (conflict) throw new RpcFailure({ kind: 'bad_request', message: 'In /x liegen schon andere Fassungen von: Eins. Nichts wurde verschoben.' });
      if (p.key === 'template_dir') folders = { ...folders, templates: p.value as string, templates_chosen: true, templates_suggested: null };
      return {};
    case 'presets.list': return { groups: [], errors: [] };
    case 'catalog.scan': return { items: [], sources: [], scan: { running: false }, hidden: [], formats: [] };
    default: return null;
  }
});
const { store } = await import('../lib/store.svelte');
const { default: SettingsFolders } = await import('./SettingsFolders.svelte');
const { default: Templates } = await import('./Templates.svelte');

const set = () => backend.calls.filter((c) => c.method === 'settings.set').map((c) => c.params);
const use = async (id: string, label: string, path: string) => {
  const field = await waitFor(() => screen.getByTestId(`folder-${id}`));
  await fireEvent.input(within(field).getByLabelText(label), { target: { value: path } });
  await fireEvent.click(within(field).getByRole('button', { name: `${label} übernehmen` }));
  return field;
};

beforeEach(() => {
  backend.reset();
  folders = start;
  conflict = false;
  Object.assign(store, { engines: [{ id: 'e1', kind: 'radiance', name: 'Radiance' }], presets: [], navigate: null, error: null });
});

describe('Ordner', () => {
  it('MDL-018/AK1, AK2, AK3: ein Modellordner für alle, je Engine ein anderer, beides geprüft', async () => {
    render(SettingsFolders);
    const field = await use('models', 'Modellordner', '/mnt/modelle');
    await waitFor(() => expect(within(field).getByTestId('folder-result').textContent).toContain('1 Modell gefunden: 1 × GGUF'));
    await waitFor(() => expect(set()).toEqual([{ key: 'download_dir', value: '/mnt/modelle' }]));
    await use('engine-radiance', 'Radiance', '/mnt/rad');
    // die Abweichung der anderen Engine bleibt
    await waitFor(() => expect(set()[1]).toEqual({ key: 'engine_model_dirs', value: { radiance: '/mnt/rad', vllm: '/home/a/hf' } }));
    await use('engine-vllm', 'vLLM', '');
    await waitFor(() => expect(set()[2]).toEqual({ key: 'engine_model_dirs', value: { vllm: '' } }));
  });

  it('CMD-005/AK5: Ordner der Templates mit Vorschlag; ein Konflikt steht am Feld', async () => {
    render(SettingsFolders);
    conflict = true;
    const field = await use('templates', 'Ordner für Templates', '/x');
    await waitFor(() => expect(within(field).getByTestId('folder-problem').textContent).toContain('Nichts wurde verschoben'));
    conflict = false;
    await fireEvent.click(screen.getByRole('button', { name: '/home/a/ai/templates verwenden' }));
    await waitFor(() => expect((screen.getByLabelText('Ordner für Templates') as HTMLInputElement).value).toBe('/home/a/ai/templates'));
  });

  it('UI-010/AK6: die Templates nennen Zweck, Start und Ordner; Modelle stehen mit Namen, der Pfad nachrangig', async () => {
    const preset = { id: 'p1', name: 'Coder', engine_id: 'e1', aliases: ['coder'], settings: { model_ref: '/home/a/ai/models/Qwen3-8B.rad', values: {}, env: {}, raw_extra: [], secret_env: {} } };
    store.presets = [{ model: '/home/a/ai/models/Qwen3-8B.rad', entry: null, presets: [preset] }] as unknown as PresetGroup[];
    render(Templates);
    const intro = screen.getByTestId('templates-intro');
    expect(intro.textContent).toContain('Startkonfiguration');
    expect(intro.textContent).toContain('wenn ein Client seinen Modellnamen anfragt');
    await waitFor(() => expect(intro.textContent).toContain('/konfig/presets'));
    expect(screen.getByText('Qwen3-8B').tagName).toBe('STRONG');
    expect(screen.getByText('/home/a/ai/models/Qwen3-8B.rad')).toBeTruthy();
    await fireEvent.click(within(intro).getByRole('button', { name: 'Ordner ändern' }));
    expect(store.navigate).toEqual({ tab: 'settings' });
  });
});
