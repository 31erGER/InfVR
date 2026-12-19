// @vitest-environment jsdom
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CatalogItem, CatalogList } from '../lib/types';
import { installBackend } from '../test/backend';
import { expectDepthOnlyOnControls } from '../test/depth';

const GIB = 1024 ** 3;

function item(name: string, over: Partial<CatalogItem> = {}): CatalogItem {
  return {
    name,
    entry: { id: `id-${name}`, location: { kind: 'path', path: `/modelle/${name}` }, origin: { kind: 'manual' }, tags: [], added_at: '' },
    state: 'present',
    facts: {
      formats: ['hf-ordner'],
      size_bytes: 16 * GIB,
      architecture: 'Qwen3ForCausalLM',
      max_context: 40960,
      dtype: 'bfloat16',
      quantization: null,
      weight_files: 5,
      modified: '2026-12-01T10:00:00Z',
      fingerprint: 'f',
      problems: [],
    },
    source: 'einzeln aufgenommen',
    engines: [{ engine_id: 'e1', name: 'vLLM', kind: 'vllm', usable: true }],
    preset_count: 2,
    last_used: null,
    running: false,
    ...over,
  } as CatalogItem;
}

let list: CatalogList;
const backend = installBackend((method, params: { path?: string; confirm?: boolean }) => {
  switch (method) {
    case 'catalog.list':
    case 'catalog.scan':
      return list;
    case 'presets.list':
      return { groups: [], errors: [] };
    case 'engines.list':
      return [];
    case 'fs.browse':
      return { path: params.path ?? '/modelle', parent: '/', dirs: [{ name: 'neu', model: true }], files: [] };
    case 'catalog.probe':
      return {
        location: { kind: 'path', path: params.path },
        name: 'neu',
        state: 'present',
        facts: { ...item('neu').facts!, formats: [], size_bytes: 1234, max_context: null },
        engines: [{ engine_id: 'e1', name: 'vLLM', kind: 'vllm', usable: false }],
        existing: null,
      };
    case 'catalog.add':
      return item('neu');
    case 'catalog.remove':
      return { presets: ['Eins', 'Zwei'], removed: !!params.confirm };
    case 'catalog.reassign':
      return { probe: null, differences: ['Format: bisher Hugging-Face-Ordner, am neuen Ort unbekannt'], applied: !!params.confirm };
    case 'catalog.estimate':
      return {
        reason: null,
        estimate: {
          weights_bytes: 15 * GIB, kv_cache_bytes: GIB, overhead_bytes: 1.5 * GIB, total_bytes: 17.5 * GIB,
          kv_bytes_per_token: 131072, max_model_len: 8192, weights_source: 'checkpoint',
          budget_bytes: 32 * GIB, kv_capacity_tokens: 100000, rating: 'uncritical', notes: [],
        },
      };
    default:
      return true;
  }
});

const { store } = await import('../lib/store.svelte');
const { default: Models } = await import('./Models.svelte');

const called = (m: string) => backend.calls.filter((c) => c.method === m);

beforeEach(() => {
  backend.reset();
  list = {
    items: [
      item('qwen', { running: true }),
      item('kaputt', { state: 'missing', facts: { ...item('x').facts!, architecture: null, dtype: null, size_bytes: 2 * GIB } }),
    ],
    sources: [
      { source: { id: 's1', kind: 'hf_cache', enabled: true }, title: 'Hugging-Face-Cache', found: 0 },
      { source: { id: 's2', kind: 'folder', path: '/modelle', max_depth: 4, enabled: true }, title: '/modelle', found: 2 },
    ],
    scan: { running: false, visited: 3, found: 2, current: null, skipped: [], finished_at: null, cancelled: false },
    file_error: null,
    total_bytes: 18 * GIB,
    hidden: [],
    formats: [{ id: 'hf-ordner', title: 'Hugging-Face-Ordner', matcher: { kind: 'builtin' } }],
  };
  store.catalog = null;
  store.engines = [
    { id: 'e1', name: 'vLLM', kind: 'vllm', program: '/x', detected_version: '0.34.0', fingerprint: 'f', default_env: {}, origin: { kind: 'external' } },
  ];
  store.presets = [{ model: 'qwen', entry: 'id-qwen', presets: [] }];
  store.navigate = null;
  store.presetSeed = null;
});

describe('Katalogansicht', () => {
  it('MDL-010/AK1, AK4, AK5: Spalten, Zahl und Gesamtgröße, laufender Server gekennzeichnet', async () => {
    render(Models);
    const row = await waitFor(() => screen.getByTestId('entry-qwen'));
    for (const text of ['Hugging-Face-Ordner', '16.0 GiB', '40.960 Tok.', 'vLLM', '2 Templates', 'vorhanden']) {
      expect(row.textContent).toContain(text);
    }
    expect(within(row).getByTitle('Modell des laufenden Servers')).toBeTruthy();
    expect(screen.getByTestId('entry-kaputt').textContent).toContain('nicht gefunden');
    expect(screen.getByTestId('catalog-summary').textContent).toBe('2 Einträge · 18.0 GiB');
  });

  it('MDL-007/AK1, AK2: Angaben des gewählten Eintrags; nicht Ablesbares heißt „unbekannt“', async () => {
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-kaputt')));
    const detail = screen.getByText('Angaben aus den Dateien').parentElement!;
    expect(detail.textContent).toContain('Architektur');
    expect(detail.textContent?.match(/unbekannt/g)?.length).toBeGreaterThanOrEqual(2);
    expect(detail.textContent).toContain('nicht erreichbar');
  });

  it('MDL-014/AK2: Fortschritt beim Einlesen und Abbruch', async () => {
    list.scan = { ...list.scan, running: true, visited: 120, found: 7, current: '/modelle/tief' };
    render(Models);
    const progress = await waitFor(() => screen.getByTestId('scan-progress'));
    expect(progress.textContent).toContain('120 Ordner, 7 Modelle');
    await fireEvent.click(screen.getByRole('button', { name: 'Abbrechen' }));
    await waitFor(() => expect(called('catalog.scan.cancel').length).toBe(1));
  });

  it('MDL-003/AK1, AK6: Ordner wählen, Erkanntes vor dem Aufnehmen sehen, auch mit unbekanntem Format', async () => {
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Modell hinzufügen' })));
    const picker = await waitFor(() => screen.getByRole('dialog'));
    await waitFor(() => expect(picker.textContent).toContain('neu'));
    await fireEvent.click(within(picker).getByRole('button', { name: 'wählen' }));
    const preview = await waitFor(() => screen.getByRole('dialog', { name: 'Erkannt' }));
    expect(preview.textContent).toContain('unbekannt – lässt sich trotzdem aufnehmen');
    expect(preview.textContent).toContain('keiner eingerichteten Engine');
    await fireEvent.click(within(preview).getByRole('button', { name: 'Aufnehmen' }));
    await waitFor(() => expect(called('catalog.add')[0]?.params).toEqual({ path: '/modelle/neu' }));
  });

  it('MDL-010/AK6, MDL-011/AK2: Template anlegen öffnet den Editor mit Modell und Engine', async () => {
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-qwen')));
    await fireEvent.click(screen.getByRole('button', { name: 'Template anlegen' }));
    expect(store.presetSeed).toEqual({ engine_id: 'e1', model_ref: '/modelle/qwen', model_entry: 'id-qwen' });
    expect(store.navigate).toEqual({ tab: 'templates' });
  });

  it('MDL-010/AK6: Pfad kopieren; im Browser kein Dateimanager', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-qwen')));
    await fireEvent.click(screen.getByRole('button', { name: 'Pfad kopieren' }));
    expect(writeText).toHaveBeenCalledWith('/modelle/qwen');
    const files = screen.getByRole('button', { name: 'Im Dateimanager zeigen' }) as HTMLButtonElement;
    const { transport } = await import('../lib/transport');
    expect(files.disabled).toBe(!transport.showInFileManager);
  });

  it('MDL-012/AK5, MDL-015/AK2: Entfernen nennt die Templates und sagt, dass nur der Verweis geht', async () => {
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-qwen')));
    await fireEvent.click(screen.getByRole('button', { name: 'Aus dem Katalog entfernen' }));
    const dialog = await waitFor(() => screen.getByRole('alertdialog'));
    expect(dialog.textContent).toContain('Die Modelldateien bleiben unverändert');
    expect(dialog.textContent).toContain('Eins, Zwei');
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Verweis entfernen' }));
    await waitFor(() => expect(called('catalog.remove').at(-1)?.params).toEqual({ id: 'id-qwen', confirm: true }));
  });

  it('MDL-013/AK3: Neuzuweisen zeigt Abweichungen vor dem Übernehmen', async () => {
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-kaputt')));
    await fireEvent.click(screen.getByRole('button', { name: 'Pfad neu zuweisen' }));
    const picker = await waitFor(() => screen.getByRole('dialog'));
    await waitFor(() => expect(picker.textContent).toContain('neu'));
    await fireEvent.click(within(picker).getByRole('button', { name: 'wählen' }));
    const check = await waitFor(() => screen.getByRole('dialog', { name: 'Pfad neu zuweisen' }));
    expect(check.textContent).toContain('Format: bisher Hugging-Face-Ordner');
    await fireEvent.click(within(check).getByRole('button', { name: 'Übernehmen' }));
    await waitFor(() => expect(called('catalog.reassign').at(-1)?.params).toEqual({ id: 'id-kaputt', path: '/modelle/neu', confirm: true }));
  });

  it('MDL-009/AK1, AK2: Anzeigename, Schlagworte und Notiz werden im Katalog gespeichert', async () => {
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-qwen')));
    await fireEvent.input(screen.getByLabelText('Anzeigename'), { target: { value: 'Qwen groß' } });
    await fireEvent.input(screen.getByLabelText('Schlagworte'), { target: { value: 'chat, schnell' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Eigene Angaben speichern' }));
    await waitFor(() =>
      expect(called('catalog.update')[0]?.params).toEqual({ id: 'id-qwen', display_name: 'Qwen groß', tags: ['chat', 'schnell'], note: '' }),
    );
  });

  it('MDL-017/AK1, AK3: Speicherschätzung für den Eintrag mit einer gewählten Engine, ohne Template', async () => {
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-qwen')));
    await fireEvent.click(screen.getByRole('button', { name: 'Speicher schätzen' }));
    const est = await waitFor(() => screen.getByTestId('catalog-estimate'));
    expect(est.textContent).toContain('Gewichte 15.0 GiB');
    expect(est.textContent).toContain('unkritisch');
    expect(called('catalog.estimate')[0]?.params).toEqual({ id: 'id-qwen', engine_id: 'e1' });
  });

  it('MDL-004/AK4: Ausgeblendete Funde stehen unter den Quellen und lassen sich wieder einblenden', async () => {
    list.hidden = [{ id: 'id-alt', location: '/modelle/alt' }];
    render(Models);
    const box = await waitFor(() => screen.getByTestId('hidden-entries'));
    expect(box.textContent).toContain('Ausgeblendet (1)');
    expect(box.textContent).toContain('/modelle/alt');
    await fireEvent.click(within(box).getByRole('button', { name: 'Einblenden' }));
    await waitFor(() => expect(called('catalog.unhide')[0]?.params).toEqual({ id: 'id-alt' }));
    await waitFor(() => expect(called('catalog.scan').length).toBeGreaterThan(0));
  });

  it('MDL-004/AK1, MDL-005/AK4: Quellen mit Schalter; eingebaute nicht entfernbar', async () => {
    render(Models);
    await waitFor(() => screen.getByText('/modelle', { selector: 'label' }));
    const removeButtons = screen.getAllByRole('button', { name: 'Entfernen' });
    expect(removeButtons.length).toBe(1);
  });

  it('MDL-010/AK8: Schalter „nur mit installierter Engine“ blendet unpassende Modelle aus', async () => {
    list.items.push(item('fremd', { engines: [{ engine_id: 'e1', name: 'vLLM', kind: 'vllm', usable: false }] }));
    render(Models);
    await waitFor(() => expect(screen.getByTestId('entry-fremd')).toBeTruthy());
    const toggle = screen.getByRole('checkbox', { name: 'nur mit installierter Engine' });
    await fireEvent.click(toggle);
    expect(screen.queryByTestId('entry-fremd')).toBeNull();
    expect(screen.getByTestId('entry-qwen')).toBeTruthy();
    await fireEvent.click(toggle);
    expect(screen.getByTestId('entry-fremd')).toBeTruthy();
  });
});

describe('Gestaltung', () => {
  it('UI-002/AK3, UI-002/AK5, UI-003/AK4: Liste flach, gewählter Eintrag über das Attribut, Dialoge schwebend', async () => {
    render(Models);
    await fireEvent.click(await waitFor(() => screen.getByTestId('entry-qwen')));
    expect(screen.getByTestId('entry-qwen').closest('[aria-pressed]')?.getAttribute('aria-pressed')).toBe('true');
    expectDepthOnlyOnControls();
    await fireEvent.click(screen.getByRole('button', { name: 'Aus dem Katalog entfernen' }));
    const dialog = await waitFor(() => screen.getByRole('alertdialog'));
    expect(dialog.classList.contains('float')).toBe(true);
    expectDepthOnlyOnControls();
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Abbrechen' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Modell hinzufügen' }));
    const picker = await waitFor(() => screen.getByRole('dialog'));
    expect(picker.classList.contains('float')).toBe(true);
    await waitFor(() => expect(picker.textContent).toContain('neu'));
    expectDepthOnlyOnControls();
  });
});
