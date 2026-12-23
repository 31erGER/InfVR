// Aufteilung des GPU-Speichers (UI-013/AK7): Modell-, Drafter-, Vision- und
// Kontext-Anteil des gemessenen Belegten. Der Kontext-Anteil wird nicht
// erfunden, sondern ist der Rest nach Abzug der Modelldateien.
import { describe, expect, it } from 'vitest';
import { memoryBreakdown, type MemoryBreakdownInput } from './memory';

const GiB = 1024 ** 3;
const file = (path: string, size: number | null) => ({ path, size_bytes: size, kind: 'model' as const });

const base: MemoryBreakdownInput = {
  usedBytes: 24 * GiB,
  totalBytes: 32 * GiB,
  ready: true,
  contextAvailable: true,
  files: [
    file('/m/Qwen3-8B-Q4_K_M.gguf', 5 * GiB),
    file('/m/draft-Qwen3-0.6B.gguf', 1 * GiB),
    file('/m/mmproj-Qwen3-f16.gguf', 2 * GiB),
  ],
  settings: {
    model_ref: '/m/Qwen3-8B-Q4_K_M.gguf',
    values: { '--model-draft': '/m/draft-Qwen3-0.6B.gguf', '--mmproj': '/m/mmproj-Qwen3-f16.gguf' },
  },
};

describe('GPU-Speicher-Aufteilung', () => {
  it('UI-013/AK7: teilt das Belegte in Modell, Drafter, Vision, Kontext-Rest und Frei', () => {
    const parts = memoryBreakdown(base);
    expect(parts?.map((p) => [p.kind, p.label, p.bytes])).toEqual([
      ['model', 'Modell', 5 * GiB],
      ['draft', 'Drafter', 1 * GiB],
      ['vision', 'Vision', 2 * GiB],
      ['context', 'Kontext & Puffer', 16 * GiB],
      ['free', 'Frei', 8 * GiB],
    ]);
  });

  it('UI-013/AK7: ohne gemessene Kontextlänge heißt der Rest „Sonstiges belegt“', () => {
    const parts = memoryBreakdown({ ...base, contextAvailable: false });
    expect(parts?.find((p) => p.kind === 'other')).toMatchObject({ label: 'Sonstiges belegt', bytes: 16 * GiB });
    expect(parts?.some((p) => p.kind === 'context')).toBe(false);
  });

  it('UI-013/AK7: fehlende Drafter- und Vision-Datei lassen nur die übrigen Anteile stehen', () => {
    const parts = memoryBreakdown({
      ...base,
      files: [file('/m/Qwen3-8B-Q4_K_M.gguf', 5 * GiB)],
      settings: { model_ref: '/m/Qwen3-8B-Q4_K_M.gguf', values: {} },
    });
    expect(parts?.map((p) => p.kind)).toEqual(['model', 'context', 'free']);
  });

  it('UI-013/AK7: geteilte Modelldateien werden über alle Teile summiert', () => {
    const parts = memoryBreakdown({
      ...base,
      files: [
        file('/m/Gross-70B-00001-of-00003.gguf', 4 * GiB),
        file('/m/Gross-70B-00002-of-00003.gguf', 4 * GiB),
        file('/m/Gross-70B-00003-of-00003.gguf', 4 * GiB),
      ],
      settings: { model_ref: '/m/Gross-70B-00001-of-00003.gguf', values: {} },
    });
    expect(parts?.find((p) => p.kind === 'model')?.bytes).toBe(12 * GiB);
  });

  it('UI-013/AK7: ohne laufenden Server, ohne Messung oder ohne bekannte Datei gibt es keine Aufteilung', () => {
    expect(memoryBreakdown({ ...base, ready: false })).toBeNull();
    expect(memoryBreakdown({ ...base, usedBytes: null })).toBeNull();
    expect(memoryBreakdown({ ...base, totalBytes: null })).toBeNull();
    expect(memoryBreakdown({ ...base, files: [], settings: null })).toBeNull();
    expect(memoryBreakdown({ ...base, files: [file('/m/x.gguf', null)] })).toBeNull();
  });

  it('UI-013/AK7: übersteigen die Dateien das Belegte (Teile auf der CPU), bleibt es bei Belegt/Frei', () => {
    expect(memoryBreakdown({ ...base, usedBytes: 6 * GiB })).toBeNull();
  });

  it('UI-013/AK7: Radiance erkennt das Modell über models[<id>].model und zerlegt den Rest mit gemeldetem KV-Cache', () => {
    const parts = memoryBreakdown({
      usedBytes: 18 * GiB,
      totalBytes: 32 * GiB,
      ready: true,
      contextAvailable: false,
      kvBytes: 6 * GiB,
      files: [file('/m/qwen3.8-27b.rad', 10 * GiB)],
      settings: {
        model_ref: 'owner/qwen3.8-27b',
        values: { 'models[qwen].model': '/m/qwen3.8-27b.rad' },
      },
    });
    expect(parts?.map((p) => [p.kind, p.label, p.bytes])).toEqual([
      ['model', 'Modell', 10 * GiB],
      ['kv', 'KV-Cache', 6 * GiB],
      ['other', 'Puffer & Treiber', 2 * GiB],
      ['free', 'Frei', 14 * GiB],
    ]);
  });

  it('UI-013/AK7: passt der gemeldete KV-Cache nicht in den Rest, bleibt es bei der bisherigen Benennung', () => {
    const parts = memoryBreakdown({ ...base, contextAvailable: false, kvBytes: 20 * GiB });
    expect(parts?.some((p) => p.kind === 'kv')).toBe(false);
    expect(parts?.find((p) => p.kind === 'other')).toMatchObject({ label: 'Sonstiges belegt', bytes: 16 * GiB });
  });

  it('UI-013/AK7: deckt der gemeldete KV-Cache den Rest genau ab, gibt es keinen Puffer-Anteil', () => {
    const parts = memoryBreakdown({ ...base, contextAvailable: false, kvBytes: 16 * GiB });
    expect(parts?.map((p) => p.kind)).toEqual(['model', 'draft', 'vision', 'kv', 'free']);
    expect(parts?.find((p) => p.kind === 'kv')).toMatchObject({ label: 'KV-Cache', bytes: 16 * GiB });
  });

  it('UI-013/AK7: ohne KV-Meldung gilt die bisherige Benennung nach gemessener Kontextlänge', () => {
    expect(memoryBreakdown({ ...base, contextAvailable: true, kvBytes: null })?.find((p) => p.kind === 'context')).toMatchObject({ label: 'Kontext & Puffer', bytes: 16 * GiB });
    expect(memoryBreakdown({ ...base, contextAvailable: false, kvBytes: null })?.find((p) => p.kind === 'other')).toMatchObject({ label: 'Sonstiges belegt', bytes: 16 * GiB });
  });

  it('UI-013/AK7: Vision wird auch über den Dateinamen erkannt, wenn die Einstellung fehlt', () => {
    const parts = memoryBreakdown({
      ...base,
      settings: { model_ref: '/m/Qwen3-8B-Q4_K_M.gguf', values: {} },
    });
    expect(parts?.find((p) => p.kind === 'vision')?.bytes).toBe(2 * GiB);
  });
});

