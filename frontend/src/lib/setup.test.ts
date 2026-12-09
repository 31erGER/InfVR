import { describe, expect, it } from 'vitest';
import { mountHint, setupSteps, setupView } from './setup';
import type { CatalogList, EngineInstallation, PresetGroup, SystemInfo } from './types';

const engine = { id: 'e1' } as EngineInstallation;
const catalog = (n: number) => ({ items: Array.from({ length: n }, () => ({})) }) as unknown as CatalogList;
const presets = (n: number) => [{ model: 'm', entry: null, presets: Array.from({ length: n }, () => ({})) }] as unknown as PresetGroup[];
const done = (...a: Parameters<typeof setupSteps>) => setupSteps(...a).map((s) => s.done);

describe('Ersteinrichtung', () => {
  it('START-003/AK1: drei Schritte; erledigt ist, wessen Ergebnis vorliegt – gleich auf welchem Weg', () => {
    expect(setupSteps([], null, []).map((s) => s.id)).toEqual(['engine', 'models', 'preset']);
    expect(done([], null, [])).toEqual([false, false, false]);
    expect(done([engine], catalog(0), presets(0))).toEqual([true, false, false]);
    // Der Katalog füllt sich auch ohne Zutun, etwa aus dem Hugging-Face-Cache.
    expect(done([], catalog(2), [])).toEqual([false, true, false]);
    expect(done([engine], catalog(1), presets(1))).toEqual([true, true, true]);
  });

  it('START-003/AK2: jeder Schritt führt in eine vorhandene Ansicht', () => {
    expect(setupSteps([], null, []).map((s) => s.tab)).toEqual(['engines', 'models', 'editor']);
  });

  it('START-003/AK3: führt ohne Engine, ist überspringbar und ausblendbar; die Liste bleibt, bis alles erledigt ist', () => {
    const open = setupSteps([], null, []);
    const engineDone = setupSteps([engine], catalog(0), []);
    const all = setupSteps([engine], catalog(1), presets(1));
    expect(setupView('guide', open)).toBe('guide');
    // übersprungen: Liste statt Führung
    expect(setupView('list', open)).toBe('list');
    // ausgeblendet
    expect(setupView('hidden', open)).toBe('none');
    // Mit registrierter Engine bleibt die Liste auf dem Dashboard …
    expect(setupView('guide', engineDone)).toBe('list');
    // … bis alle Schritte erledigt sind.
    expect(setupView('guide', all)).toBe('none');
    expect(setupView('list', all)).toBe('none');
  });

  it('START-003/AK5: im Container die eingehängten Ordner und wie weitere eingehängt werden', () => {
    const info: SystemInfo = {
      mode: 'server',
      version: '0.1.0',
      container: true,
      model_root: '/modelle',
      model_mounts: [
        { path: '/modelle', empty: true },
        { path: '/hf', empty: false },
      ],
      secret_store: 'Umgebung',
      secrets_persistent: false,
    };
    const hint = mountHint(info)!;
    expect(hint.mounts).toContain('/modelle (leer)');
    expect(hint.mounts).toContain('/hf');
    expect(hint.more).toContain('INFVR_MODELLE');
    expect(mountHint({ ...info, model_mounts: [] })!.mounts).toContain('noch keiner unter /modelle');
    // außerhalb eines Containers kein Hinweis
    expect(mountHint({ ...info, container: false })).toBeNull();
    expect(mountHint(null)).toBeNull();
  });
});
