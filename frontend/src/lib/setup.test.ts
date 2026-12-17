import { describe, expect, it } from 'vitest';
import { assistantShown, chooseEngine, chooseModel, currentStep, keep, loadableFor, modelsFor, mountHint, setupSteps, startChoice, suggestName, templatesFor, type SetupChoice } from './setup';
import type { CatalogItem, EngineInstallation, EntryView, ServerPreset, SystemInfo, TemplateInfo } from './types';

const engine = { id: 'e1', name: 'Radiance', detected_version: '2.10.1' } as EngineInstallation;
const preset = { id: 'p1', name: 'Qwen4', engine_id: 'e1', aliases: ['qwen4'] } as unknown as ServerPreset;
const model = { ref: '/m/Qwen4-35B.rad', entry: 'm1', name: 'Qwen4 35B' };

describe('Einrichtungsassistent', () => {
  it('START-003/AK1: vier Schritte; erledigt ist, wessen Ergebnis vorliegt', () => {
    const open = startChoice([]);
    const steps = setupSteps(open, [], []);
    expect(steps.map((s) => s.title)).toEqual(['Engine', 'Modell', 'Template', 'Verbinden']);
    expect(steps.map((s) => s.done)).toEqual([false, false, false, false]);

    const all = { ...open, engine: 'e1', model, preset: 'p1', answered: true };
    const done = setupSteps(all, [engine], [preset]);
    expect(done.map((s) => s.done)).toEqual([true, true, true, true]);
    expect(done.map((s) => s.result)).toEqual(['Radiance 2.10.1', 'Qwen4 35B', 'Qwen4 · Modellname qwen4', 'Antwort erhalten']);
    // ohne Engine oder Template ist offen, was darauf aufbaut
    expect(setupSteps(all, [], [preset]).map((s) => s.done)).toEqual([false, false, false, false]);
    expect(setupSteps(all, [engine], []).map((s) => s.done)).toEqual([true, true, false, false]);
  });

  it('START-003/AK1: Vorhandenes ist wählbar – die einzige Engine ist schon gewählt', () => {
    expect(startChoice([engine]).engine).toBe('e1');
    expect(startChoice([engine, { ...engine, id: 'e2' }]).engine).toBeNull();
  });

  it('START-003/AK10: „Ändern“ öffnet einen Schritt und verwirft nichts; offen wird nur, was nicht mehr gilt', () => {
    const all = { ...startChoice([engine]), model, preset: 'p1', answered: true };
    const at = (c: SetupChoice) => currentStep(c, setupSteps(c, [engine, { ...engine, id: 'e2' }], [preset]));
    expect(at(all)).toBe('connect');
    const back = { ...all, open: 'model' as const };
    expect(at(back)).toBe('model');
    expect(setupSteps(back, [engine], [preset]).every((s) => s.done)).toBe(true);
    // unverändert verlassen oder dasselbe noch einmal wählen
    expect(keep(back)).toEqual(all);
    expect(chooseModel(back, model)).toEqual(all);
    expect(chooseEngine({ ...all, open: 'engine' }, 'e1', [])).toEqual(all);
    // ein anderes Modell braucht ein anderes Template
    const other = chooseModel(back, { ...model, ref: '/m/anders.rad' });
    expect(other).toMatchObject({ engine: 'e1', preset: null, answered: false });
    expect(at(other)).toBe('template');
    // eine andere Engine behält das Modell nur, wenn sie es lesen kann
    const item = (usable: boolean) => [{ entry: { id: 'm1' }, engines: [{ engine_id: 'e2', usable }] }] as unknown as CatalogItem[];
    expect(chooseEngine(all, 'e2', item(true))).toMatchObject({ engine: 'e2', model, preset: null });
    expect(at(chooseEngine(all, 'e2', item(false)))).toBe('model');
    // ein offener Schritt gilt nicht, solange ein früherer kein Ergebnis hat
    expect(at({ ...all, engine: null, open: 'template' })).toBe('engine');
  });

  it('START-003/AK3: führt von selbst nur ohne Engine und wenn nicht übersprungen; sonst auf Aufruf', () => {
    expect(assistantShown('guide', 0, false)).toBe(true);
    expect(assistantShown('guide', 1, false)).toBe(false);
    expect(assistantShown('hidden', 0, false)).toBe(false);
    expect(assistantShown('list', 0, false)).toBe(false);
    expect(assistantShown('hidden', 3, true)).toBe(true);
  });

  it('START-003/AK2: nur Modelle und Ladbares, das die Engine lesen kann', () => {
    const item = (name: string, usable: boolean, state = 'present') =>
      ({ name, state, engines: [{ engine_id: 'e1', usable }] }) as unknown as CatalogItem;
    const r = modelsFor([item('b', true), item('a', true), item('gguf', false), item('weg', true, 'missing')], 'e1');
    expect(r.usable.map((i) => i.name)).toEqual(['a', 'b']);
    expect(r.others).toBe(2);
    const entry = (id: string, engineKind: string, action: string, kind: string) =>
      ({ entry: { id, engine: engineKind, action }, state: { kind } }) as unknown as EntryView;
    const list = [
      entry('neu', 'radiance', 'hf_download', 'not_installed'),
      entry('da', 'radiance', 'hf_download', 'installed'),
      entry('image', 'radiance', 'docker_pull', 'not_installed'),
      entry('fremd', 'paiton', 'hf_download', 'not_installed'),
    ];
    expect(loadableFor(list, 'radiance').map((v) => v.entry.id)).toEqual(['neu']);
  });

  it('START-003/AK2: mitgelieferte Templates nur zum gewählten Modell, auch bei selbst abgelegter Datei', () => {
    const t = (id: string, entry: string) => ({ template: { id, entry, engine: 'radiance' } }) as unknown as TemplateInfo;
    const templates = [t('t-iq4', 'iq4'), t('t-iq5', 'iq5')];
    const entries = [{ id: 'iq4', file: 'qwen4-iq4-1215.rad', other_names: ['qwen4-iq4.rad'] }, { id: 'iq5', file: 'qwen4-iq5.rad' }];
    const pick = (ref: string, item: Partial<CatalogItem> | null = null) =>
      templatesFor(templates, entries, 'radiance', { ...model, ref }, item as CatalogItem | null).map((x) => x.template.id);
    expect(pick('/opt/radiance/models/qwen4-iq5.rad')).toEqual(['t-iq5']);
    expect(pick('/anders/umbenannt.rad', { recommendation: 'iq4' })).toEqual(['t-iq4']);
    // auch unter einem älteren Dateinamen
    expect(pick('/opt/radiance/models/qwen4-iq4.rad')).toEqual(['t-iq4']);
    expect(pick('/m/anderes.rad')).toEqual([]);
  });

  it('CMD-009/AK11: allgemeine Templates nur ohne abgestimmtes und nur mit eigenen Werten', () => {
    const t = (id: string, values: object, entry?: string) => ({ template: { id, entry, engine: 'radiance', values, variants: [] } }) as unknown as TemplateInfo;
    const templates = [t('iq4', { tp: 1 }, 'iq4'), t('allgemein', { model: '{model_path}', tp: 1 }), t('leer', { model: '{model_path}' })];
    const pick = (ref: string) => templatesFor(templates, [{ id: 'iq4', file: 'iq4.rad' }], 'radiance', { ...model, ref }, null).map((x) => x.template.id);
    expect(pick('/m/iq4.rad')).toEqual(['iq4']);
    expect(pick('/m/anderes.rad')).toEqual(['allgemein']);
  });

  it('GW-003/AK6: Vorschlag für den Modellnamen in der Form des Dienstes', () => {
    expect(suggestName('/m/Qwen4-35B-A3B-iq4r.rad', [])).toBe('qwen4-35b-a3b-iq4r');
    expect(suggestName('Qwen/Qwen3.8 Coder_7B', [])).toBe('qwen3.8-coder-7b');
    expect(suggestName('/m/qwen4.rad', ['qwen4', 'qwen4-2'])).toBe('qwen4-3');
    expect(suggestName('///', [])).toBe('modell');
    // ENG-031/AK7: weder Endung noch Nummer der Teildatei
    expect(suggestName('/m/Gross-70B-Q4_K_M-00001-of-00003.gguf', [])).toBe('gross-70b-q4-k-m');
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
