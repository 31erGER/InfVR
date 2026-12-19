import { describe, expect, it } from 'vitest';
import { comparePresets, filterCompare, pickComparePartner } from './compare';
import type { ServerPreset } from './types';

function preset(id: string, name: string, over: Partial<ServerPreset> = {}): ServerPreset {
  return {
    id,
    name,
    engine_id: 'e1',
    aliases: [],
    settings: {
      model_ref: '/models/qwen3.8-27b-iq5r-v4.rad',
      model_entry: 'm1',
      values: {},
      env: {},
      raw_extra: [],
      secret_env: {},
    },
    schema_version_snapshot: '2.10.1',
    updated_at: '2026-12-19T08:00:00Z',
    ...over,
  };
}

describe('comparePresets', () => {
  it('CMD-011/AK1: wählt als Vergleichspartner bevorzugt ein weiteres Template desselben Modells', () => {
    const a = preset('a', 'Qwen3.8 Agenten', { settings: { model_ref: '/m/qwen38.rad', model_entry: 'm1', values: {}, env: {}, raw_extra: [], secret_env: {} } });
    const other = preset('b', 'Qwen4', { settings: { model_ref: '/m/qwen4.rad', model_entry: 'm2', values: {}, env: {}, raw_extra: [], secret_env: {} } });
    const sameModel = preset('c', 'Qwen3.8 Lang', { settings: { model_ref: '/m/qwen38.rad', model_entry: 'm1', values: {}, env: {}, raw_extra: [], secret_env: {} } });

    expect(pickComparePartner(a, [a, other, sameModel])?.id).toBe('c');
    expect(pickComparePartner(a, [a, other])?.id).toBe('b');
    expect(pickComparePartner(a, [a])).toBeNull();
  });

  it('CMD-011/AK2, AK3: gleicht wiederholbare Einzel-Abschnitte ohne Scheindifferenzen ab und trennt Geheimnisse', () => {
    const multi = preset('multi', 'Qwen3.8-27B IQ5R, mehrere Agenten', {
      aliases: ['qwen3.8-27b'],
      default_for_model: true,
      guard: { id: 'qwen4-denken', enabled: true },
      settings: {
        model_ref: '/m/qwen3.8-27b-iq5r-v4.rad',
        model_entry: 'm1',
        values: {
          'memory.queue-reserve': 2,
          'models[qwen3.8-27b].kv-cache-dtype': 'bf16',
          'models[qwen3.8-27b].max-model-len': 81920,
          'models[qwen3.8-27b].max-num-seqs': 4,
          'models[qwen3.8-27b].sched-policy': 'throughput',
          'models[qwen3.8-27b].temp': 1.0,
        },
        env: { ROCR_VISIBLE_DEVICES: 'GPU-1' },
        secret_env: { RADIANCE_API_KEY: 'rad-key' },
        raw_extra: ['--verbose'],
      },
    });
    const single = preset('single', 'Qwen3.8-27B IQ5R, eine Sitzung (160k)', {
      aliases: ['qwen3.8-27b-lang'],
      default_for_model: false,
      settings: {
        model_ref: '/m/qwen3.8-27b-iq5r-v4.rad',
        model_entry: 'm1',
        values: {
          'memory.queue-reserve': 2,
          'models[qwen3.8-27b-lang].kv-cache-dtype': 'bf16',
          'models[qwen3.8-27b-lang].max-model-len': 160000,
          'models[qwen3.8-27b-lang].max-num-seqs': 1,
          'models[qwen3.8-27b-lang].temp': 1.0,
          'models[qwen3.8-27b-lang].vision-tower-placement': 'ram',
        },
        env: { ROCR_VISIBLE_DEVICES: 'GPU-1' },
        secret_env: { RADIANCE_API_KEY: 'other-key' },
        raw_extra: [],
      },
    });

    const res = comparePresets(multi, single, { engineName: () => 'Radiance' });
    const params = res.sections.find((s) => s.id === 'params')!;
    const byLabel = Object.fromEntries(params.rows.map((r) => [r.label, r]));

    // Identische Werte trotz abweichender Abschnitts-ID bleiben gleich (AK3).
    expect(byLabel['kv-cache-dtype'].kind).toBe('same');
    expect(byLabel['temp'].kind).toBe('same');
    expect(byLabel['queue-reserve'].kind).toBe('same');

    // Echte Unterschiede werden klar erkannt (AK2).
    expect(byLabel['max-model-len']).toMatchObject({ kind: 'changed', left: '81920', right: '160000', groupTag: 'models' });
    expect(byLabel['max-num-seqs']).toMatchObject({ kind: 'changed', left: '4', right: '1' });
    expect(byLabel['sched-policy']).toMatchObject({ kind: 'only-left', left: 'throughput', right: null });
    expect(byLabel['vision-tower-placement']).toMatchObject({ kind: 'only-right', left: null, right: 'ram' });

    // Die unterschiedlichen Abschnittsnamen stehen unter Grundlagen.
    const basics = res.sections.find((s) => s.id === 'basics')!;
    expect(basics.rows.find((r) => r.label === 'Abschnitt models')).toMatchObject({
      kind: 'changed',
      left: 'qwen3.8-27b',
      right: 'qwen3.8-27b-lang',
    });

    // Geheimnisse stehen nur als Verweis, Freitext wird erfasst (AK2).
    const extra = res.sections.find((s) => s.id === 'extra')!;
    expect(extra.rows.find((r) => r.label === 'RADIANCE_API_KEY')).toMatchObject({
      kind: 'changed',
      left: '@geheim:rad-key',
      right: '@geheim:other-key',
    });
    expect(extra.rows.find((r) => r.label === 'Freitext-Argumente')).toMatchObject({
      kind: 'only-left',
      left: '--verbose',
      right: null,
    });
  });

  it('CMD-011/AK3: bei mehreren Einträgen in einem wiederholbaren Abschnitt bleiben die genauen Exemplar-Schlüssel erhalten', () => {
    const a = preset('a', 'Zwei Modelle', {
      settings: {
        model_ref: null,
        values: {
          'models[m1].temp': 0.7,
          'models[m2].temp': 1.0,
        },
        env: {},
        raw_extra: [],
        secret_env: {},
      },
    });
    const b = preset('b', 'Ein Modell', {
      settings: {
        model_ref: null,
        values: {
          'models[m1].temp': 0.7,
        },
        env: {},
        raw_extra: [],
        secret_env: {},
      },
    });
    const params = comparePresets(a, b).sections.find((s) => s.id === 'params')!;
    expect(params.rows).toHaveLength(2);
    expect(params.rows.find((r) => r.groupTag === 'models[m1]')?.kind).toBe('same');
    expect(params.rows.find((r) => r.groupTag === 'models[m2]')?.kind).toBe('only-left');
  });

  it('CMD-011/AK4: filterCompare filtert nach Unterschieden und Suchtext', () => {
    const a = preset('a', 'A', {
      settings: {
        model_ref: '/m/x.gguf',
        values: { '--ctx-size': 32768, '--temp': 0.8 },
        env: {},
        raw_extra: [],
        secret_env: {},
      },
    });
    const b = preset('b', 'B', {
      settings: {
        model_ref: '/m/x.gguf',
        values: { '--ctx-size': 160000, '--temp': 0.8 },
        env: {},
        raw_extra: [],
        secret_env: {},
      },
    });
    const res = comparePresets(a, b);
    const diffs = filterCompare(res, { onlyDiffs: true, query: '' });
    expect(diffs.flatMap((s) => s.rows).map((r) => r.label)).toEqual(['--ctx-size']);

    const all = filterCompare(res, { onlyDiffs: false, query: 'temp' });
    expect(all.flatMap((s) => s.rows).map((r) => r.label)).toEqual(['--temp']);
  });
});
