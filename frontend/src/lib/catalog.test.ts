import { describe, expect, it } from 'vitest';
import { emptyFilter, filterCatalog, pickerOrder } from './catalog';
import type { CatalogItem } from './types';

function item(name: string, over: Partial<CatalogItem> = {}, facts: Partial<NonNullable<CatalogItem['facts']>> = {}): CatalogItem {
  return {
    name,
    entry: {
      id: name,
      location: { kind: 'path', path: `/modelle/${name}` },
      origin: { kind: 'manual' },
      tags: [],
      added_at: '',
    },
    state: 'present',
    facts: {
      formats: ['hf-ordner'],
      size_bytes: 1000,
      architecture: 'LlamaForCausalLM',
      max_context: 8192,
      dtype: 'bfloat16',
      quantization: null,
      weight_files: 1,
      modified: '2026-12-01T00:00:00Z',
      fingerprint: 'f',
      problems: [],
      ...facts,
    },
    source: 'einzeln aufgenommen',
    engines: [{ engine_id: 'e1', name: 'vLLM', kind: 'vllm', usable: true }],
    preset_count: 0,
    last_used: null,
    running: false,
    ...over,
  } as CatalogItem;
}

describe('Katalogliste', () => {
  it('MDL-010/AK2: Suche über Name, Pfad, Architektur und Schlagworte', () => {
    const items = [
      item('qwen'),
      item('llama', {}, { architecture: 'Qwen3ForCausalLM' }),
      { ...item('mistral'), entry: { ...item('mistral').entry, tags: ['chat'] } },
      { ...item('x'), entry: { ...item('x').entry, location: { kind: 'path' as const, path: '/daten/besonders/x' } } },
    ];
    const names = (q: string) => filterCatalog(items, { ...emptyFilter, query: q }).map((i) => i.name);
    expect(names('qwen')).toEqual(['llama', 'qwen']);
    expect(names('chat')).toEqual(['mistral']);
    expect(names('besonders')).toEqual(['x']);
  });

  it('MDL-010/AK3: filtern nach Format, Engine, Quelle und Zustand; sortieren', () => {
    const items = [
      item('a', { source: '/modelle' }, { size_bytes: 10, modified: '2026-01-01T00:00:00Z' }),
      item('b', { state: 'missing', last_used: '2026-12-06T00:00:00Z' }, { size_bytes: 30 }),
      item('c', { engines: [{ engine_id: 'e1', name: 'vLLM', kind: 'vllm', usable: false }] }, { formats: [], size_bytes: null }),
    ];
    const names = (f: Partial<typeof emptyFilter>) => filterCatalog(items, { ...emptyFilter, ...f }).map((i) => i.name);
    expect(names({ format: 'unbekannt' })).toEqual(['c']);
    expect(names({ engine: 'e1' })).toEqual(['a', 'b']);
    expect(names({ source: '/modelle' })).toEqual(['a']);
    expect(names({ state: 'missing' })).toEqual(['b']);
    expect(names({ sort: 'size' })).toEqual(['b', 'a', 'c']);
    expect(names({ sort: 'used' })).toEqual(['b', 'a', 'c']);
    expect(names({ sort: 'modified' })[0]).toBe('b');
  });

  it('MDL-010/AK8: Schalter „nur mit installierter Engine“ filtert auf Einträge mit mindestens einer passenden Engine', () => {
    const items = [
      item('rad', { engines: [{ engine_id: 'e1', name: 'Radiance', kind: 'radiance', usable: true }, { engine_id: 'e2', name: 'llama.cpp', kind: 'llamacpp', usable: false }] }),
      item('gguf', { engines: [{ engine_id: 'e1', name: 'Radiance', kind: 'radiance', usable: false }, { engine_id: 'e2', name: 'llama.cpp', kind: 'llamacpp', usable: true }] }),
      item('none', { engines: [{ engine_id: 'e1', name: 'Radiance', kind: 'radiance', usable: false }] }),
      item('empty', { engines: [] }),
    ];
    expect(filterCatalog(items, { ...emptyFilter, usableOnly: true }).map((i) => i.name)).toEqual(['gguf', 'rad']);
    expect(filterCatalog(items, { ...emptyFilter, usableOnly: false }).map((i) => i.name)).toEqual(['empty', 'gguf', 'none', 'rad']);
  });

  it('MDL-010/AK7: 500 Einträge, jede Such- oder Filteränderung in unter 16 ms', () => {
    const many = Array.from({ length: 500 }, (_, i) => item(`modell-${i}`, {}, { architecture: i % 2 ? 'Qwen3ForCausalLM' : 'LlamaForCausalLM' }));
    filterCatalog(many, { ...emptyFilter, query: 'warm' });
    const times = ['m', 'mo', 'modell-4', 'qwen', 'xyz'].map((q) => {
      const start = performance.now();
      filterCatalog(many, { ...emptyFilter, query: q, sort: 'size' });
      return performance.now() - start;
    });
    const worst = Math.max(...times);
    console.log(`MESSUNG MDL-010/AK7 Katalog mit 500 Einträgen filtern: ${worst.toFixed(2)} ms langsamste Eingabe (Grenze 16 ms)`);
    expect(worst).toBeLessThan(16);
  });

  it('MDL-008/AK2: In der Modellauswahl stehen für die Engine verwendbare Einträge vorn', () => {
    const items = [
      item('aaa', { engines: [{ engine_id: 'e1', name: 'vLLM', kind: 'vllm', usable: false }] }),
      item('zzz'),
    ];
    expect(pickerOrder(items, 'e1').map((i) => i.name)).toEqual(['zzz', 'aaa']);
    expect(pickerOrder(items, null).map((i) => i.name)).toEqual(['aaa', 'zzz']);
  });
});
