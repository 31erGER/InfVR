// @vitest-environment jsdom
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DownloadJob, EngineInstallation, EntryView, Recommendations, TemplateInfo } from '../lib/types';
import { installBackend } from '../test/backend';

const GIB = 1024 ** 3;
const entry = (over: Partial<EntryView['entry']>, state: EntryView['state'] = { kind: 'not_installed' }): EntryView => ({
  entry: {
    id: 'qwen', group: 'Modelle', title: 'Qwen 35B', action: 'hf_download', source_url: 'https://huggingface.co/org/qwen', engine: 'paiton',
    tier: 'ausgewogen', why: 'Gute Programmierleistung bei 24 GB.', repo: 'org/qwen', disk_bytes: 40 * GIB, vram_mib: 22528, checked: ['source_url', 'disk_bytes'],
    ...over,
  },
  state,
});

let list: Recommendations;
let jobs: DownloadJob[];
const templates: TemplateInfo[] = [
  {
    template: { id: 'paiton-qwen', title: 'Paiton: Qwen 35B', engine: 'paiton', entry: 'qwen', checked: false, source: 'Anleitung', provisional: [], values: {}, variants: [] },
    origin: 'shipped',
    file: 'mitgeliefert',
  },
];
const engines = [{ id: 'e-paiton', name: 'Paiton', kind: 'paiton', program: 'docker', detected_version: '1', fingerprint: 'f', default_env: {}, origin: { kind: 'external' } }] as unknown as EngineInstallation[];
const job = (over: Partial<DownloadJob>): DownloadJob => ({ id: 'j1', entry: 'qwen', title: 'Qwen 35B', state: 'running', message: '', command: 'hf download org/qwen', target: '/daten/modelle', ...over });

let ownText = '';
const backend = installBackend((method, params: { entry?: string; confirm?: boolean; id?: string; text?: string }) => {
  switch (method) {
    case 'downloads.remove_partial':
      return { freed_bytes: 4e9, freed: '4.0 GB', message: 'Teile unter /daten/modelle/org/qwen entfernt' };
    case 'downloads.delete':
      if (!params.confirm) return { confirm: { path: '/daten/modelle/org/qwen/q.gguf', size_bytes: 40e9, size: '40.0 GB' } };
      return { freed_bytes: 40e9, freed: '40.0 GB', path: '/daten/modelle/org/qwen/q.gguf' };
    case 'recommendations.get':
      return { text: ownText || 'format = 1\n', origin: list.origin, version: list.version, notes: list.notes };
    case 'recommendations.save':
      if (params.text?.includes('kaputt')) throw new Error('Zeile 2: unbekannter Schlüssel „kaputt“');
      ownText = params.text ?? '';
      list = { ...list, origin: 'own' };
      return list;
    case 'recommendations.reset':
      ownText = '';
      list = { ...list, origin: 'shipped' };
      return list;
    case 'recommendations.sync':
      list = { ...list, origin: 'remote', version: 5, synced_at: 1_766_300_000, remote_version: 5 };
      return list;
    case 'recommendations.merge_curated':
      list = {
        ...list,
        origin: 'own',
        version: 5,
        curated_updates: undefined,
        entries: [...list.entries, entry({ id: 'muse-remote', group: 'Modelle', title: 'Muse Glimmer 1.5' })],
      };
      return { added: 1, recommendations: list };
    case 'recommendations.discover':
      return {
        query: (params as { query?: string })?.query ?? '',
        sort: (params as { sort?: string })?.sort ?? 'lastModified',
        items: [
          {
            repo: 'Tangenius/Muse-Glimmer-1.5-30B-U5-DFlash2-Radiance',
            file: 'muse15-u5.rad',
            extra_files: ['muse15.jinja'],
            title: 'Muse Glimmer 1.5 30B U5 DFlash2 Radiance',
            source_url: 'https://huggingface.co/Tangenius/Muse-Glimmer-1.5-30B-U5-DFlash2-Radiance',
            likes: 14,
            downloads: 200,
            last_modified: '2026-12-20T18:00:00.000Z',
            gated: false,
            in_marketplace: false,
          },
        ],
      };
    case 'recommendations.import_hf': {
      const added = entry({
        id: 'radiance-muse15-u5',
        group: 'Für Radiance',
        title: 'Muse Glimmer 1.5 30B U5 DFlash2 Radiance',
        engine: 'radiance',
        repo: 'Tangenius/Muse-Glimmer-1.5-30B-U5-DFlash2-Radiance',
        file: 'muse15-u5.rad',
        extra_files: ['muse15.jinja'],
      });
      list = { ...list, origin: 'own', entries: [...list.entries, added] };
      return { entry: added.entry, recommendations: list };
    }
    case 'recommendations.list':
      return list;
    case 'templates.list':
      return { templates, errors: [] };
    case 'downloads.list':
      return jobs;
    case 'engines.list':
      return engines;
    case 'downloads.start':
      if (!params.confirm) {
        return {
          confirm: { entry: params.entry, title: 'Qwen 35B', source: 'https://huggingface.co/org/qwen', size_bytes: 40 * GIB, size: '42,9 GB', target: '/daten/modelle/org/qwen', command: 'hf download org/qwen', free_bytes: 500 * GIB },
        };
      }
      jobs = [job({ state: 'queued' })];
      return jobs[0];
    case 'downloads.cancel':
      return { cancelling: params.id };
    case 'templates.preset':
      return { preset: { id: 'neu', name: 'Paiton: Qwen 35B', engine_id: 'e-paiton', settings: {}, schema_version_snapshot: '', updated_at: '' }, unset: ['--gpu-id'], deviations: [], notes: ['Variante nach Bildschirm'] };
    case 'presets.list':
      return { groups: [], errors: [] };
    default:
      return null;
  }
});

const { store } = await import('../lib/store.svelte');
const { default: View } = await import('./Recommendations.svelte');
const called = (m: string) => backend.calls.filter((c) => c.method === m);
const card = (id: string) => screen.getByTestId(`entry-${id}`);

beforeEach(async () => {
  backend.reset();
  jobs = [];
  ownText = '';
  list = {
    origin: 'shipped',
    version: 3,
    notes: [],
    entries: [
      entry({}),
      entry({ id: 'paiton-img', group: 'Engines', title: 'Paiton-Image', action: 'docker_pull', engine: 'paiton', image: 'example/paiton:1', tier: '', vram_mib: undefined, why: 'Engine im Container.', checked: ['engine', 'why', 'disk_bytes'] }),
      entry({ id: 'quelle', group: 'Modelle', title: 'Nur Quelle', action: 'manual_only', source_url: 'javascript:alert(1)', disk_bytes: undefined }, { kind: 'manual' }),
    ],
  };
  store.downloads = [];
  store.engines = engines;
});

describe('Empfehlungen', () => {
  it('UI-007/AK1: Karten je Gruppe wie in der Liste mit Titel, Engine, Einstufung, GPU-Speicher, Größe, Begründung und Zustand', async () => {
    render(View);
    await waitFor(() => expect(card('qwen')).toBeTruthy());
    expect(screen.getAllByRole('heading', { level: 3 }).map((h) => h.textContent)).toEqual(['Modelle', 'Engines']);
    const c = card('qwen');
    for (const text of ['Qwen 35B', 'paiton', 'ausgewogen', 'ca. 22.0 GiB', '40.0 GiB', 'Gute Programmierleistung bei 24 GB.', 'nicht geladen']) {
      expect(c.textContent).toContain(text);
    }
    expect(within(card('quelle')).getByTestId('entry-state').textContent).toBe('nur über die Quelle');
    // ohne Bezug kein „Laden“
    expect(within(card('quelle')).queryByRole('button', { name: 'Laden' })).toBeNull();
  });

  it('UI-007/AK2: „Laden“ zeigt zuerst Quelle, Größe, Ziel und freien Platz; danach Fortschritt, Geschwindigkeit, Restzeit und „Abbrechen“', async () => {
    // Fortschritt erreicht den Zustand über die Verbindung zum Dienst
    store.start();
    await waitFor(() => expect(store.connected).toBe(true));
    render(View);
    await fireEvent.click(await waitFor(() => within(card('qwen')).getByRole('button', { name: 'Laden' })));
    const dialog = await waitFor(() => screen.getByTestId('download-confirm'));
    for (const text of ['https://huggingface.co/org/qwen', '42,9 GB', '/daten/modelle/org/qwen', '500.0 GiB']) expect(dialog.textContent).toContain(text);
    expect(called('downloads.start')[0]!.params).toEqual({ entry: 'qwen' });
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Laden' }));
    await waitFor(() => expect(called('downloads.start').length).toBe(2));
    expect(called('downloads.start')[1]!.params).toEqual({ entry: 'qwen', confirm: true });
    // Fortschritt kommt als Ereignis des Dienstes
    await backend.emit({ kind: 'download', job: job({ bytes_done: 10 * GIB, bytes_total: 40 * GIB, speed_bps: 100 * 1024 ** 2, eta_s: 330 }) });
    const progress = await waitFor(() => within(card('qwen')).getByTestId('entry-progress'));
    expect(progress.textContent).toContain('10.0 GiB von 40.0 GiB');
    expect(progress.textContent).toContain('100 MiB/s');
    expect(progress.textContent).toContain('noch 5 min 30 s');
    expect((progress.querySelector('progress') as HTMLProgressElement).value).toBe(10 * GIB);
    await fireEvent.click(within(card('qwen')).getByRole('button', { name: 'Abbrechen' }));
    await waitFor(() => expect(called('downloads.cancel').length).toBe(1));
    expect(called('downloads.cancel')[0]!.params).toEqual({ id: 'j1' });
  });

  it('UI-007/AK3: „Quelle öffnen“ in einem neuen Tab ohne Bezug zur Seite; nur Adressen über HTTP(S)', async () => {
    render(View);
    const link = await waitFor(() => within(card('qwen')).getByRole('link', { name: 'Quelle öffnen' }));
    expect(link.getAttribute('href')).toBe('https://huggingface.co/org/qwen');
    expect(link.getAttribute('target')).toBe('_blank');
    expect(link.getAttribute('rel')).toBe('noopener noreferrer');
    // eine andere Art Adresse wird nicht verlinkt
    expect(within(card('quelle')).queryByRole('link')).toBeNull();
    // die Oberfläche selbst lädt nichts von der Quelle
    expect(called('downloads.start').length).toBe(0);
  });

  it('UI-007/AK4: Angaben ohne Beleg an der Quelle stehen einmal je Karte als „ungeprüft“', async () => {
    render(View);
    await waitFor(() => expect(card('qwen')).toBeTruthy());
    // Qwen: nur Größe belegt
    expect(within(card('qwen')).getByTestId('entry-unchecked').textContent).toBe('ungeprüft: Engine, GPU-Speicher, Beschreibung');
    expect(card('qwen').textContent?.match(/ungeprüft/g)).toHaveLength(1);
    // Image: Engine, Beschreibung, Größe belegt
    expect(within(card('paiton-img')).queryByTestId('entry-unchecked')).toBeNull();
  });

  it('UI-007/AK5: nach dem Laden bietet die Ansicht an, das mitgelieferte Template anzulegen', async () => {
    list.entries[0] = { ...list.entries[0]!, state: { kind: 'installed' }, path: '/daten/modelle/org/qwen' };
    render(View);
    const offer = await waitFor(() => within(card('qwen')).getByTestId('entry-template'));
    expect(offer.textContent).toContain('Paiton: Qwen 35B');
    await fireEvent.click(within(offer).getByRole('button', { name: 'Template übernehmen' }));
    await waitFor(() => expect(called('templates.preset').length).toBe(1));
    expect(called('templates.preset')[0]!.params).toEqual({ template: 'paiton-qwen', installation: 'e-paiton', entry: 'qwen' });
    const result = await waitFor(() => screen.getByTestId('template-result'));
    expect(result.textContent).toContain('--gpu-id');
    await fireEvent.click(within(result).getByRole('button', { name: 'Im Editor öffnen' }));
    expect(store.selectedPresetId).toBe('neu');
    expect(store.navigate).toEqual({ tab: 'templates' });
    // ohne Bezug keine Vorlage
    expect(within(card('paiton-img')).queryByTestId('entry-template')).toBeNull();
  });

  it('UI-007/AK7: unvollständige Teile entfernen nennt den frei gewordenen Platz', async () => {
    list.entries[0] = entry({}, { kind: 'partial' });
    render(View);
    const c = await waitFor(() => card('qwen'));
    await fireEvent.click(within(c).getByRole('button', { name: 'Teile entfernen' }));
    await waitFor(() => expect(called('downloads.remove_partial')[0]?.params).toEqual({ entry: 'qwen' }));
    await waitFor(() => expect(card('qwen').textContent).toContain('4.0 GB frei geworden'));
  });

  it('UI-007/AK7: nur selbst Geladenes lässt sich löschen, mit Rückfrage zu Pfad und Größe', async () => {
    list.entries[0] = { ...entry({}, { kind: 'installed' }), owned: true };
    list.entries[1] = { ...list.entries[1]!, state: { kind: 'installed' } };
    render(View);
    const c = await waitFor(() => card('qwen'));
    expect(within(card('paiton-img')).queryByRole('button', { name: 'Löschen' })).toBeNull();
    await fireEvent.click(within(c).getByRole('button', { name: 'Löschen' }));
    const dialog = await waitFor(() => screen.getByTestId('delete-confirm'));
    expect(dialog.textContent).toContain('/daten/modelle/org/qwen/q.gguf');
    expect(dialog.textContent).toContain('40.0 GB');
    expect(called('downloads.delete')[0]?.params).toEqual({ entry: 'qwen' });
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Endgültig löschen' }));
    await waitFor(() => expect(called('downloads.delete')[1]?.params).toEqual({ entry: 'qwen', confirm: true }));
    await waitFor(() => expect(screen.queryByTestId('delete-confirm')).toBeNull());
  });

  it('UI-007/AK8: Liste als Text bearbeiten; Fehlerhaftes wird abgewiesen, die Vorlage ist wiederherstellbar', async () => {
    render(View);
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Liste bearbeiten' })));
    const area = (await waitFor(() => screen.getByLabelText('Empfehlungsliste (TOML)'))) as HTMLTextAreaElement;
    expect(area.value).toBe('format = 1\n');
    await fireEvent.input(area, { target: { value: 'format = 1\nkaputt = 2\n' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('unbekannter Schlüssel'));
    await fireEvent.input(area, { target: { value: 'format = 1\nversion = 4\n' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(called('recommendations.save')[1]?.params).toEqual({ text: 'format = 1\nversion = 4\n' }));
    await waitFor(() => expect(screen.getByText(/eigene Fassung · Stand/)).toBeTruthy());
    window.confirm = vi.fn(() => true);
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Mitgelieferte Fassung wiederherstellen' })));
    await waitFor(() => expect(called('recommendations.reset').length).toBe(1));
  });

  it('MDL-010/AK8: Marketplace-Schalter „nur mit installierter Engine“ filtert nach eingerichteten Engines', async () => {
    list.entries.push(entry({ id: 'rad-only', group: 'Radiance', title: 'Qwen Radiance', engine: 'radiance' }));
    render(View);
    await waitFor(() => expect(card('rad-only')).toBeTruthy());
    const toggle = screen.getByRole('checkbox', { name: 'nur mit installierter Engine' });
    await fireEvent.click(toggle);
    expect(screen.queryByTestId('entry-rad-only')).toBeNull();
    expect(card('qwen')).toBeTruthy();
  });

  it('DL-011/AK1, AK2: Liste aktualisieren ruft recommendations.sync auf und übernimmt neue kuratierte Einträge in eigene Fassung', async () => {
    render(View);
    const syncBtn = await waitFor(() => screen.getByTestId('market-sync'));
    await fireEvent.click(syncBtn);
    await waitFor(() => expect(called('recommendations.sync').length).toBe(1));
    await waitFor(() => expect(screen.getByText(/aktualisiert · Stand 5/)).toBeTruthy());

    // Bei eigener Fassung mit neuen kuratierten Einträgen erscheint der Übernehmen-Balken
    list = { ...list, origin: 'own', version: 3, curated_updates: 1 };
    render(View);
    const mergeBox = await waitFor(() => screen.getByTestId('market-merge'));
    expect(mergeBox.textContent).toContain('1 neuer kuratierter Eintrag');
    await fireEvent.click(within(mergeBox).getByRole('button', { name: 'In eigene Liste übernehmen' }));
    await waitFor(() => expect(called('recommendations.merge_curated').length).toBe(1));
    await waitFor(() => expect(card('muse-remote')).toBeTruthy());
  });

  it('DL-012/AK1, AK2: Hugging-Face-Entdeckung fragt erst auf Klick ab und übernimmt Fund samt Begleitdatei in den Marketplace', async () => {
    render(View);
    const openBtn = await waitFor(() => screen.getByTestId('market-discover-toggle'));
    await fireEvent.click(openBtn);
    const panel = await waitFor(() => screen.getByTestId('hf-discover'));
    // Öffnen allein löst keine Netzabfrage aus
    expect(called('recommendations.discover').length).toBe(0);

    await fireEvent.input(within(panel).getByLabelText('Hugging Face durchsuchen'), { target: { value: 'muse' } });
    await fireEvent.click(within(panel).getByRole('button', { name: 'Abrufen' }));
    await waitFor(() => expect(called('recommendations.discover').length).toBe(1));
    expect(called('recommendations.discover')[0]?.params).toEqual({ query: 'muse', sort: 'lastModified', limit: 24 });

    const item = await waitFor(() => within(panel).getByTestId('hf-item-muse15-u5.rad'));
    expect(item.textContent).toContain('+muse15.jinja');
    await fireEvent.click(within(item).getByRole('button', { name: 'In Marketplace übernehmen' }));
    await waitFor(() => expect(called('recommendations.import_hf').length).toBe(1));
    expect(called('recommendations.import_hf')[0]?.params).toEqual({
      repo: 'Tangenius/Muse-Glimmer-1.5-30B-U5-DFlash2-Radiance',
      file: 'muse15-u5.rad',
      extra_files: ['muse15.jinja'],
    });
    const importedCard = await waitFor(() => card('radiance-muse15-u5'));
    expect(importedCard.textContent).toContain('muse15.jinja');
    expect(within(item).getByText('Im Marketplace')).toBeTruthy();
  });
});
