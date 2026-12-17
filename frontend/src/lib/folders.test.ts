import { describe, expect, it } from 'vitest';
import { displayName, folderProblem, folderResult, isHubId } from './folders';
import type { FolderCheck } from './types';

const check = (c: Partial<FolderCheck>): FolderCheck => ({
  path: '/home/a/ai/models',
  state: 'ok',
  writable: true,
  found: 23,
  formats: [{ title: 'Hugging-Face-Ordner', count: 4 }, { title: 'GGUF', count: 19 }],
  engines: [
    { engine_id: 'e1', name: 'Radiance', kind: 'radiance', usable: 4, reads: ['Hugging-Face-Ordner', 'Radiance-Modelldatei'] },
    { engine_id: 'e2', name: 'vLLM', kind: 'vllm', usable: 4, reads: ['Hugging-Face-Ordner'] },
  ],
  incomplete: false,
  ...c,
});

describe('Ordner', () => {
  it('MDL-018/AK2, AK5: nennt Zahl je Format und was die gewählte Engine davon liest', () => {
    const r = folderResult(check({}), 'e1');
    expect(r.found).toBe('23 Modelle gefunden: 19 × GGUF, 4 × Hugging-Face-Ordner');
    expect(r.usable).toEqual(['Radiance kann davon 4 lesen. Radiance liest: Hugging-Face-Ordner, Radiance-Modelldatei.']);
    expect(r.notes).toEqual([]);
    expect(folderResult(check({}), null).usable).toHaveLength(2);
    const none = check({ found: 1, formats: [{ title: 'GGUF', count: 1 }], engines: [{ ...check({}).engines[0], usable: 0 }] });
    expect(folderResult(none, 'e1').found).toContain('1 Modell gefunden');
    expect(folderResult(none, 'e1').usable[0]).toContain('kann davon keines lesen');
    expect(folderResult(check({ found: 0, formats: [] }), 'e1')).toMatchObject({ found: expect.stringContaining('Noch keine Modelle'), usable: [] });
  });

  it('MDL-018/AK1, AK2: nennt, was gegen einen Ordner spricht', () => {
    expect(folderProblem(check({}))).toBeNull();
    for (const [state, text] of [['missing', 'gibt es nicht'], ['file', 'ist eine Datei'], ['unreadable', 'nicht lesen'], ['model', 'einzelnes Modell']] as const)
      expect(folderProblem(check({ state }))).toContain(text);
    const r = folderResult(check({ writable: false, incomplete: true }), 'e1');
    expect(r.notes.join(' ')).toContain('Downloads gehen nicht');
    expect(r.notes.join(' ')).toContain('10 Sekunden');
  });

  it('START-003/AK9, MDL-018/AK6: ein Name ist nie ein Pfad; Kennungen haben zwei Teile', () => {
    expect(displayName('/home/a/ai/models/')).toBe('models');
    expect(displayName('/m/Qwen4-35B-iq4r.rad')).toBe('Qwen4-35B-iq4r');
    expect(displayName('Qwen/Qwen3-8B')).toBe('Qwen3-8B');
    expect(displayName('/m/Gross-70B-Q4_K_M-00001-of-00003.gguf')).toBe('Gross-70B-Q4_K_M');
    expect(isHubId('Qwen/Qwen3-8B')).toBe(true);
    for (const no of ['Qwen3', '/m/x', './a/b', 'a/b/c', '../x']) expect(isHubId(no)).toBe(false);
  });
});
