// @vitest-environment jsdom
// Standard-Templates je Modell (CMD-010) und „Speichern unter …“ (CMD-004/AK2) in Liste,
// Editor, Katalog, Startseite und Zielauswahl gegen einen simulierten Dienst.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { groupStandards, suggestSaveAs } from '../lib/standards';
import type { CatalogItem, CatalogList, EngineInstallation, GatewayStatus, ServerPreset, StandardPreset } from '../lib/types';
import { idleSnapshot, installBackend, RpcFailure } from '../test/backend';

vi.stubGlobal('ResizeObserver', class { observe() {} unobserve() {} disconnect() {} });

const engine: EngineInstallation = {
  id: 'e1', name: 'Radiance', kind: 'radiance', program: '/x/radiance',
  detected_version: '2.7.0', fingerprint: 'f', default_env: {}, origin: { kind: 'external' },
};

function preset(id: string, name: string, model: string, alias: string | null): ServerPreset {
  return {
    id, name, engine_id: 'e1',
    settings: { model_ref: `/modelle/${model}`, model_entry: `id-${model}`, values: { '--port': 4711 }, env: {}, raw_extra: [], secret_env: {} },
    schema_version_snapshot: '2.7.0', updated_at: '', aliases: alias ? [alias] : [],
  } as ServerPreset;
}
function standard(id: string, name: string, model: string, alias: string, more: Partial<StandardPreset> = {}): StandardPreset {
  return {
    preset: preset(id, name, model, more.taken_by ? null : alias), model, model_name: alias,
    purpose: `${name} für mehrere Agenten.`, checked: false, source: 'Modellkarte des Anbieters', notes: ['eine Notiz'], ...more,
  };
}

let own: ServerPreset[] = [];
let standards: StandardPreset[] = [];
let refuse: string | null = null;

const item = (name: string) => ({
  name, state: 'present', facts: null, source: 'Ordner',
  entry: { id: `id-${name}`, location: { kind: 'path', path: `/modelle/${name}` }, origin: { kind: 'manual' }, tags: [], added_at: '' },
  engines: [{ engine_id: 'e1', name: 'Radiance', kind: 'radiance', usable: true }],
  preset_count: 0, last_used: null, running: false,
}) as unknown as CatalogItem;
const catalog = (): CatalogList => ({
  items: [item('gross'), item('klein')], sources: [],
  scan: { running: false, visited: 0, found: 0, current: null, skipped: [], finished_at: null, cancelled: false },
  file_error: null, total_bytes: 0, hidden: [], formats: [],
});
const groups = () => (own.length ? [{ model: 'gross', entry: 'id-gross', presets: own }] : []);

const backend = installBackend((method, params: { preset?: ServerPreset }) => {
  switch (method) {
    case 'engines.list': return [engine];
    case 'presets.list': return { groups: groups(), standards, errors: [] };
    case 'catalog.list': return catalog();
    case 'status': return idleSnapshot;
    case 'engines.schema':
      return {
        schema: { source: 'help_output', sections: [{ key: '', repeatable: false, params: [{ name: '--port', aliases: [], value_type: { kind: 'integer' }, default: 8000, help: 'Port.', deprecated: false }] }] },
        from_cache: true, version: '2.7.0', changes: null, own_model_switching: false,
        grouping: { warnings: [], groups: [{ id: 'essential', title: 'Wesentliches', hint: '', params: [{ key: '--port', section: '', name: '--port', priority: 1, basic: true, is_new: false }] }] },
      };
    case 'command.preview': return { line: 'radiance serve', segments: [], config_file: null, endpoint_url: 'http://127.0.0.1:8000' };
    case 'presets.check': return [];
    case 'presets.save':
      if (refuse) throw new RpcFailure({ kind: 'bad_request', message: refuse });
      own = [...own.filter((o) => o.id !== params.preset!.id), params.preset!];
      return params.preset;
    case 'server.start': return { state: { state: 'starting', pid: 7, stage: 'lädt', started_at_ms: Date.now() }, warnings: [] };
    default: return null;
  }
});

const { store } = await import('../lib/store.svelte');
const { default: Templates } = await import('./Templates.svelte');
const { default: Editor } = await import('./Editor.svelte');
const { default: Models } = await import('./Models.svelte');
const { default: Endpoint } = await import('./Endpoint.svelte');
const { default: TargetSwitch } = await import('./TargetSwitch.svelte');
const saves = () => backend.calls.filter((c) => c.method === 'presets.save').map((c) => (c.params as { preset: ServerPreset }).preset);
const starts = () => backend.calls.filter((c) => c.method === 'server.start').map((c) => (c.params as { preset: ServerPreset }).preset);

beforeEach(() => {
  backend.reset();
  refuse = null;
  own = [preset('p1', 'Mein Groß', 'gross', 'mein-gross')];
  standards = [
    standard('s1', 'Groß, fein', 'gross', 'gross'),
    standard('s2', 'Groß, lang', 'gross', 'gross-lang'),
    standard('s3', 'Vorgaben der Engine', 'klein', 'klein'),
  ];
  store.selectedPresetId = null;
  store.navigate = null;
  store.error = null;
  store.state = { state: 'idle' };
  store.run = null;
  store.engines = [engine];
  store.presets = groups();
  store.standards = standards;
  store.catalog = catalog();
  store.loaded = true;
});

/** Ändert den Port im Editor */
async function changePort(value: string) {
  const port = await waitFor(() => screen.getByDisplayValue('4711'));
  await fireEvent.input(port, { target: { value } });
  await fireEvent.change(port);
}

describe('Standard-Templates', () => {
  it('CMD-010/AK6: eigene und Standard-Templates getrennt, diese nach Modell gruppiert', async () => {
    render(Templates);
    const list = await waitFor(() => screen.getByRole('complementary', { name: 'Templates' }));
    const collection = within(list).getByRole('region', { name: 'Standard-Templates' });
    expect(within(collection).queryByRole('button', { name: /Mein Groß/ })).toBeNull();
    expect(within(list).getByRole('button', { name: /Mein Groß/ })).toBeTruthy();
    expect(collection.textContent).toContain('Sie bleiben, wie sie sind');
    const models = [...collection.querySelectorAll('details')].map((d) => [d.querySelector('summary strong')?.textContent, d.querySelectorAll('button').length]);
    expect(models).toEqual([['gross', 2], ['klein', 1]]);
    expect(groupStandards(standards).map((g) => g.standards.length)).toEqual([2, 1]);
  });

  it('CMD-010/AK3, AK6: im Editor unveränderlich, mit Zweck, Prüfstand und eingeklappter Herkunft', async () => {
    store.selectedPresetId = 's1';
    render(Editor);
    const about = await waitFor(() => screen.getByTestId('standard-about'));
    expect(about.textContent).toContain('Groß, fein für mehrere Agenten.');
    expect(about.textContent).toContain('noch nicht geprüft');
    const source = about.querySelector('details')!;
    expect(source.open).toBe(false);
    expect(source.textContent).toContain('Modellkarte des Anbieters');
    expect(screen.getByTestId('standard-badge').textContent).toContain('Standard-Template');
    for (const name of ['Speichern', 'Löschen', 'Duplizieren']) expect(screen.queryByRole('button', { name })).toBeNull();
    expect(screen.queryByLabelText('Name des Templates')).toBeNull();
    expect(screen.queryByTestId('endpoint-fields')).toBeNull();

    // ausprobieren geht: Der geänderte Wert startet, gespeichert wird nichts
    await changePort('9000');
    await waitFor(() => expect(screen.getAllByText('geändert').length).toBeGreaterThan(0));
    await fireEvent.click(screen.getByRole('button', { name: 'Starten' }));
    await waitFor(() => expect(starts().length).toBe(1));
    expect(starts()[0].settings.values['--port']).toBe(9000);
    expect(saves()).toEqual([]);
  });

  it('CMD-004/AK2, CMD-010/AK3: „Speichern unter …“ macht daraus ein eigenes mit dem Modellnamen', async () => {
    store.selectedPresetId = 's1';
    render(Editor);
    await changePort('9000');
    await fireEvent.click(screen.getByRole('button', { name: 'Speichern unter …' }));
    const form = screen.getByTestId('save-as');
    const name = within(form).getByLabelText('Name des neuen Templates') as HTMLInputElement;
    expect(name.value).toBe('Groß, fein (angepasst)');
    expect((within(form).getByLabelText('Modellname in der Anfrage') as HTMLInputElement).value).toBe('gross');
    expect(form.textContent).toContain('bekommen dann dein Template');
    await fireEvent.input(name, { target: { value: 'Groß für Pi' } });
    await fireEvent.click(within(form).getByRole('button', { name: 'Als eigenes Template speichern' }));
    await waitFor(() => expect(saves().length).toBe(1));
    const [saved] = saves();
    expect(saved).toMatchObject({ name: 'Groß für Pi', aliases: ['gross'], default_for_model: false });
    expect(saved.settings.values['--port']).toBe(9000);
    expect(['s1', 'p1']).not.toContain(saved.id);
    // danach ist das eigene offen und lässt sich speichern
    await waitFor(() => expect(screen.getByRole('button', { name: 'Löschen' })).toBeTruthy());
    expect((screen.getByLabelText('Name des Templates') as HTMLInputElement).value).toBe('Groß für Pi');
    expect(store.standards[0].preset.settings.values['--port']).toBe(4711);
  });

  it('CMD-004/AK2: ein eigenes lässt sich ebenso unter neuem Namen speichern; das Original bleibt', async () => {
    store.selectedPresetId = 'p1';
    render(Editor);
    await changePort('9000');
    await fireEvent.click(screen.getByRole('button', { name: 'Speichern unter …' }));
    const form = screen.getByTestId('save-as');
    expect((within(form).getByLabelText('Modellname in der Anfrage') as HTMLInputElement).value).toBe('');

    // ein vergebener Name: Meldung am Formular, die Eingabe bleibt
    refuse = 'den Modellnamen gibt es schon';
    await fireEvent.click(within(form).getByRole('button', { name: 'Als eigenes Template speichern' }));
    await waitFor(() => expect(screen.getByTestId('save-as-error').textContent).toContain('gibt es schon'));
    refuse = null;
    await fireEvent.click(within(form).getByRole('button', { name: 'Als eigenes Template speichern' }));
    await waitFor(() => expect(own.length).toBe(2));
    expect(own[0].settings.values['--port']).toBe(4711);
    expect(own[1]).toMatchObject({ name: 'Mein Groß (Kopie)', aliases: [] });
    expect(own[1].settings.values['--port']).toBe(9000);
  });

  it('CMD-004/AK2: der Vorschlag weicht vergebenen Namen aus', () => {
    const taken = standard('s4', 'Groß, fein', 'gross', 'gross', { taken_by: 'Mein Groß' });
    expect(suggestSaveAs(taken.preset, taken, [])).toEqual({ name: 'Groß, fein (angepasst)', modelName: '' });
    expect(suggestSaveAs(own[0], null, [preset('x', 'Mein Groß (Kopie)', 'gross', 'x')]).name).toBe('Mein Groß (Kopie) 2');
  });

  it('CMD-010/AK4: trägt ein eigenes den Modellnamen, steht das am Standard-Template', async () => {
    store.standards = [standard('s1', 'Groß, fein', 'gross', 'gross', { taken_by: 'Mein Groß' })];
    store.selectedPresetId = 's1';
    render(Editor);
    const about = await waitFor(() => screen.getByTestId('standard-about'));
    expect(about.textContent).toContain('Nicht per Anfrage erreichbar');
    expect(about.textContent).toContain('„Mein Groß“');
  });

  it('CMD-010/AK4: im Katalog startet ohne eigenes das Standard-Template, bei mehreren nach Wahl', async () => {
    own = [];
    store.presets = [];
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-klein')));
    await fireEvent.click(screen.getByRole('button', { name: 'Starten' }));
    await waitFor(() => expect(starts().map((p) => p.id)).toEqual(['s3']));

    await fireEvent.click(screen.getByTestId('entry-gross'));
    expect(screen.getByTestId('standards-of-model').querySelectorAll('li').length).toBe(2);
    await fireEvent.click(screen.getByRole('button', { name: 'Starten' }));
    const choose = await waitFor(() => screen.getByTestId('choose-standard'));
    await fireEvent.click(within(choose).getByRole('button', { name: '„Groß, lang“ starten' }));
    await waitFor(() => expect(starts().map((p) => p.id)).toEqual(['s3', 's2']));
    expect(saves()).toEqual([]);
  });

  it('CMD-010/AK4: auf der Startseite und als Ziel des festen Namens', async () => {
    store.gateway = { enabled: true, address: 'http://127.0.0.1:8790/v1', models: [], state: { kind: 'idle' }, history: [] } as unknown as GatewayStatus;
    const page = render(Endpoint);
    const more = screen.getByTestId('standard-names') as HTMLDetailsElement;
    expect(more.open).toBe(false);
    expect(more.querySelector('summary')?.textContent).toContain('3 weitere Modellnamen');
    const line = within(more).getByTestId('template-s2');
    expect(line.textContent).toContain('gross-lang');
    expect(line.textContent).toContain('gross · Radiance');
    expect(within(line).getByRole('button', { name: 'Ansehen' })).toBeTruthy();
    expect(within(screen.getByTestId('templates')).queryByTestId('template-s2')).toBeNull();
    page.unmount();

    render(TargetSwitch);
    const group = document.querySelector('optgroup[label="Standard-Templates"]')!;
    expect([...group.querySelectorAll('option')].map((o) => o.value)).toEqual(['s1', 's2', 's3']);
  });
});
