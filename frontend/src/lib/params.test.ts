import { describe, expect, it } from 'vitest';
import {
  buildGroupNav,
  differingServerSettings,
  FAVORITES_GROUP_ID,
  favoriteKey,
  parseFavorites,
  toggleFavoriteKey,
  filterGroups,
  filterInstanceBlocks,
  groupInstanceBlock,
  flagExampleNotes,
  flagExamples,
  flagHelpParagraphs,
  flagInfo,
  flagInputHint,
  flagSummary,
  flagTypeLabel,
  humanizeFlagName,
  instanceBlocks,
  parseInput,
  removeInstance,
  repeatableSections,
  sectionChangedCount,
  serverSettingKeys,
  validInstanceId,
  widgetFor,
} from './params';
import type { Grouping, ParamDef, ParamSchema } from './types';

const def = (name: string, value_type: ParamDef['value_type'], extra: Partial<ParamDef> = {}): ParamDef => ({
  name,
  aliases: [],
  value_type,
  default: null,
  help: '',
  deprecated: false,
  ...extra,
});

const schema: ParamSchema = {
  source: 'introspection',
  sections: [
    {
      key: '',
      repeatable: false,
      params: [
        def('--port', { kind: 'integer' }, { default: 8000, help: 'Port des Servers.' }),
        def('--kv-cache-dtype', { kind: 'string' }, { help: 'Datentyp des KV-Cache.' }),
        def('--enforce-eager', { kind: 'bool', negation: null }, { aliases: ['-ee'] }),
        def('--rare', { kind: 'float' }),
      ],
    },
  ],
};

const grouping: Grouping = {
  warnings: [],
  groups: [
    {
      id: 'essential',
      title: 'Wesentliches',
      hint: '',
      params: [{ key: '--port', section: '', name: '--port', priority: 1, basic: true, is_new: false }],
    },
    {
      id: 'memory',
      title: 'Speicher',
      hint: '',
      params: [
        { key: '--kv-cache-dtype', section: '', name: '--kv-cache-dtype', priority: 1, basic: false, is_new: false },
        { key: '--enforce-eager', section: '', name: '--enforce-eager', priority: 2, basic: false, is_new: false },
      ],
    },
    {
      id: 'uncategorized',
      title: 'Nicht zugeordnet',
      hint: '',
      params: [{ key: '--rare', section: '', name: '--rare', priority: null, basic: false, is_new: true }],
    },
  ],
};

const names = (groups: ReturnType<typeof filterGroups>) => groups.flatMap((g) => g.params.map((p) => p.name));

describe('FLAG-003 Suche und Filter, FLAG-013 gestufte Anzeige', () => {
  it('FLAG-013/AK1: ohne Experten-Umschalter nur Basis-Parameter', () => {
    expect(names(filterGroups(grouping, schema, {}, { query: '', changedOnly: false, expert: false }))).toEqual(['--port']);
  });

  it('FLAG-013/AK1: ohne Zuordnung (keine Basis-Flags) ist alles sichtbar statt nichts', () => {
    const flat: Grouping = { warnings: [], groups: [{ ...grouping.groups[2], params: grouping.groups.flatMap((g) => g.params.map((p) => ({ ...p, basic: false }))) }] };
    expect(names(filterGroups(flat, schema, {}, { query: '', changedOnly: false, expert: false })).length).toBe(4);
  });

  it('FLAG-013/AK2: mit Umschalter alle', () => {
    expect(names(filterGroups(grouping, schema, {}, { query: '', changedOnly: false, expert: true })).length).toBe(4);
  });

  it('FLAG-013/AK3: gesetzte Flags sind immer sichtbar', () => {
    const values = { '--rare': 0.5 };
    expect(names(filterGroups(grouping, schema, values, { query: '', changedOnly: false, expert: false }))).toEqual(['--port', '--rare']);
  });

  it('FLAG-003/AK1, AK4: Suche über Name, Alias und Beschreibung, auch ausgeblendete', () => {
    const opts = { changedOnly: false, expert: false };
    expect(names(filterGroups(grouping, schema, {}, { ...opts, query: 'kv' }))).toEqual(['--kv-cache-dtype']);
    expect(names(filterGroups(grouping, schema, {}, { ...opts, query: '-EE' }))).toEqual(['--enforce-eager']);
    expect(names(filterGroups(grouping, schema, {}, { ...opts, query: 'datentyp' }))).toEqual(['--kv-cache-dtype']);
  });

  it('FLAG-003/AK3: nur Werte, die vom Standard abweichen', () => {
    const values = { '--port': 8000, '--rare': 0.5 };
    expect(names(filterGroups(grouping, schema, values, { query: '', changedOnly: true, expert: true }))).toEqual(['--rare']);
  });

  it('FLAG-003/AK2: über 100 Flags in unter 16 ms je Eingabe', () => {
    const many: ParamSchema = {
      source: 'introspection',
      sections: [{ key: '', repeatable: false, params: Array.from({ length: 400 }, (_, i) => def(`--flag-${i}`, { kind: 'string' }, { help: 'x'.repeat(200) })) }],
    };
    const big: Grouping = {
      warnings: [],
      groups: [{ id: 'uncategorized', title: 'x', hint: '', params: many.sections[0].params.map((p) => ({ key: p.name, section: '', name: p.name, priority: null, basic: false, is_new: true })) }],
    };
    filterGroups(big, many, {}, { query: 'flag-3', changedOnly: false, expert: true });
    // Jede einzelne Eingabe zählt, nicht der Durchschnitt.
    const times = ['f', 'fl', 'fla', 'flag-1', 'flag-19', 'xxx'].map((q) => {
      const start = performance.now();
      filterGroups(big, many, {}, { query: q, changedOnly: false, expert: false });
      return performance.now() - start;
    });
    const worst = Math.max(...times);
    // DIST-006/AK1: Messwert für den Bericht (tools/leistung.ps1)
    console.log(`MESSUNG FLAG-003/AK2 Suche über 400 Flags: ${worst.toFixed(2)} ms langsamste Eingabe (Grenze 16 ms)`);
    expect(worst).toBeLessThan(16);
  });
});

describe('FLAG-002 typgerechte Bedienelemente', () => {
  it('FLAG-002/AK1: Bedienelement je Werttyp', () => {
    expect(widgetFor({ kind: 'bool', negation: null })).toBe('switch');
    expect(widgetFor({ kind: 'enum', choices: ['a'] })).toBe('select');
    expect(widgetFor({ kind: 'integer' })).toBe('number');
    expect(widgetFor({ kind: 'float' })).toBe('number');
    expect(widgetFor({ kind: 'string_list' })).toBe('list');
    expect(widgetFor({ kind: 'json_object' })).toBe('json');
    expect(widgetFor({ kind: 'string' })).toBe('text');
  });

  it('FLAG-002/AK2: unpassende Eingaben sind fehlerhaft und werden nicht übernommen', () => {
    expect(parseInput({ kind: 'integer' }, '42')).toEqual({ ok: true, value: 42 });
    expect(parseInput({ kind: 'integer' }, '4.2').ok).toBe(false);
    expect(parseInput({ kind: 'float' }, '0.9')).toEqual({ ok: true, value: 0.9 });
    expect(parseInput({ kind: 'float' }, 'abc').ok).toBe(false);
    expect(parseInput({ kind: 'enum', choices: ['a', 'b'] }, 'c').ok).toBe(false);
    expect(parseInput({ kind: 'json_object' }, '{"a": 1}')).toEqual({ ok: true, value: { a: 1 } });
    expect(parseInput({ kind: 'json_object' }, '["*"]')).toEqual({ ok: true, value: ['*'] });
    expect(parseInput({ kind: 'json_object' }, '1').ok).toBe(false);
    expect(parseInput({ kind: 'string_list' }, 'a\nb\n')).toEqual({ ok: true, value: ['a', 'b'] });
    expect(parseInput({ kind: 'string_list' }, '').ok).toBe(false);
  });

  it('ENG-012/AK5, FLAG-002/AK1: Werte in mehreren Formen (Radiance) – JSON, wo es JSON ist, sonst Text', () => {
    expect(widgetFor({ kind: 'any' })).toBe('text');
    expect(parseInput({ kind: 'any' }, '[0, 1]')).toEqual({ ok: true, value: [0, 1] });
    expect(parseInput({ kind: 'any' }, '{"vram": "none"}')).toEqual({ ok: true, value: { vram: 'none' } });
    expect(parseInput({ kind: 'any' }, 'unload')).toEqual({ ok: true, value: 'unload' });
    expect(parseInput({ kind: 'any' }, 'all')).toEqual({ ok: true, value: 'all' });
    expect(parseInput({ kind: 'any' }, '2')).toEqual({ ok: true, value: 2 });
    expect(parseInput({ kind: 'any' }, 'null').ok).toBe(false);
  });
});

describe('Flag-Karten: Name, Kurzfassung, Beispiele (E-052)', () => {
  it('humanizeFlagName macht aus dem Flag-Token einen lesbaren Namen', () => {
    expect(humanizeFlagName('--max-model-len')).toBe('Max Model Len');
    expect(humanizeFlagName('--n-gpu-layers')).toBe('N Gpu Layers');
    expect(humanizeFlagName('port')).toBe('Port');
    expect(humanizeFlagName('-mml')).toBe('Mml');
    expect(humanizeFlagName('')).toBe('');
  });

  it('flagSummary nimmt den ersten Satz des Hilftexts', () => {
    expect(flagSummary(def('--x', { kind: 'integer' }, { help: 'Höchste Kontextlänge (Tokens).\nMehr dazu.' }))).toBe('Höchste Kontextlänge (Tokens).');
    expect(flagSummary(def('--x', { kind: 'integer' }, { help: 'Ein Satz ohne Punkt' }))).toBe('Ein Satz ohne Punkt');
    expect(flagSummary(def('--x', { kind: 'integer' }, { help: 'Erste Zeile\nZweite Zeile.' }))).toBe('Erste Zeile');
  });

  it('flagSummary fällt ohne Hilftext auf eine typbezogene Angabe zurück', () => {
    expect(flagSummary(def('--x', { kind: 'bool', negation: null }))).toBe('Die Engine beschreibt dieses Flag nicht. Ein- oder Ausschalter.');
    expect(flagSummary(def('--x', { kind: 'enum', choices: ['a'] }))).toBe('Die Engine beschreibt dieses Flag nicht. Auswahl aus festen Werten.');
    expect(flagSummary(def('--x', { kind: 'integer' }, { help: '   ' }))).toBe('Die Engine beschreibt dieses Flag nicht. Ganzzahl.');
  });

  it('flagExamples leitet Beispiele aus Typ und Standard ab, nie Empfehlungen', () => {
    expect(flagExamples(def('--x', { kind: 'enum', choices: ['a', 'b'] }))).toEqual(['a', 'b']);
    expect(flagExamples(def('--x', { kind: 'bool', negation: '--no-x' }))).toEqual(['ein (--x)', 'aus (--no-x)']);
    expect(flagExamples(def('--x', { kind: 'bool', negation: null }))).toEqual(['ein', 'aus']);
    expect(flagExamples(def('--x', { kind: 'integer' }, { default: 8192 }))).toEqual(['8192', '16384', '4096']);
    expect(flagExamples(def('--x', { kind: 'integer' }))).toEqual(['1', '10']);
    expect(flagExamples(def('--x', { kind: 'float' }, { default: 0.7 }))).toEqual(['0.7', '1.4', '0.35']);
    expect(flagExamples(def('--x', { kind: 'float' }))).toEqual(['0.5', '1.0']);
    expect(flagExamples(def('--x', { kind: 'integer' }, { default: 0 }))).toEqual(['0']);
    expect(flagExamples(def('--x', { kind: 'string' }))).toEqual(['ein Textwert']);
    expect(flagExamples(def('--x', { kind: 'string_list' }))).toEqual(['ein Eintrag je Zeile']);
    expect(flagExamples(def('--x', { kind: 'json_object' }))).toEqual(['{"schlüssel": "wert"}']);
    expect(flagExamples(def('--x', { kind: 'any' }))).toEqual(['Text oder JSON']);
  });

  it('flagInfo bündelt Standard, aktuellen Wert und Beispiele ohne erfundene Empfehlung', () => {
    const info = flagInfo(def('--max-model-len', { kind: 'integer' }, { default: 8192, help: 'Höchste Kontextlänge.\nMehr.' }), 4096);
    expect(info).toEqual({
      name: 'Max Model Len',
      summary: 'Höchste Kontextlänge.',
      help: 'Höchste Kontextlänge.\nMehr.',
      typeLabel: 'Ganzzahl',
      inputHint: 'Eine Ganzzahl eingeben; ein leeres Feld lässt den Standard der Engine gelten.',
      helpParagraphs: ['Höchste Kontextlänge.\nMehr.'],
      aliases: [],
      deprecated: false,
      changed: true,
      standard: 8192,
      hasStandard: true,
      set: true,
      current: 4096,
      examples: ['8192', '16384', '4096'],
      exampleNotes: [
        { value: '8192', note: 'Standard der Engine' },
        { value: '16384', note: 'doppelt so groß wie der Standard' },
        { value: '4096', note: 'halb so groß wie der Standard' },
      ],
      recommendation: null,
    });
    const unset = flagInfo(def('--x', { kind: 'string' }), undefined);
    expect(unset.hasStandard).toBe(false);
    expect(unset.standard).toBeNull();
    expect(unset.set).toBe(false);
    expect(unset.current).toBeNull();
    expect(unset.changed).toBe(false);
    expect(unset.recommendation).toBeNull();
  });
});

describe('Flag-Erklärung: Typ, Eingabe, Absätze, Beispielhinweise (E-053)', () => {
  it('flagTypeLabel nennt den Werttyp auf Deutsch', () => {
    expect(flagTypeLabel(def('--x', { kind: 'bool', negation: null }))).toBe('Ein- oder Ausschalter');
    expect(flagTypeLabel(def('--x', { kind: 'enum', choices: ['a', 'b', 'c'] }))).toBe('Auswahl aus 3 Werten');
    expect(flagTypeLabel(def('--x', { kind: 'enum', choices: ['a'] }))).toBe('Auswahl aus 1 Wert');
    expect(flagTypeLabel(def('--x', { kind: 'integer' }))).toBe('Ganzzahl');
    expect(flagTypeLabel(def('--x', { kind: 'float' }))).toBe('Dezimalzahl');
    expect(flagTypeLabel(def('--x', { kind: 'string' }))).toBe('Text');
    expect(flagTypeLabel(def('--x', { kind: 'string_list' }))).toBe('Liste von Textwerten');
    expect(flagTypeLabel(def('--x', { kind: 'json_object' }))).toBe('JSON-Objekt');
    expect(flagTypeLabel(def('--x', { kind: 'any' }))).toBe('Beliebiger Wert (Text oder JSON)');
  });

  it('flagInputHint beschreibt je Werttyp die Eingabe und das leere Feld', () => {
    expect(flagInputHint(def('--x', { kind: 'bool', negation: null }))).toBe('Ein oder aus wählen; ein leeres Feld lässt den Standard der Engine gelten.');
    expect(flagInputHint(def('--x', { kind: 'enum', choices: ['a'] }))).toBe('Einen der aufgeführten Werte wählen; ein leeres Feld lässt den Standard der Engine gelten.');
    expect(flagInputHint(def('--x', { kind: 'integer' }))).toBe('Eine Ganzzahl eingeben; ein leeres Feld lässt den Standard der Engine gelten.');
    expect(flagInputHint(def('--x', { kind: 'float' }))).toBe('Eine Dezimalzahl eingeben; ein leeres Feld lässt den Standard der Engine gelten.');
    expect(flagInputHint(def('--x', { kind: 'string' }))).toBe('Einen Text eingeben; ein leeres Feld lässt den Standard der Engine gelten.');
    expect(flagInputHint(def('--x', { kind: 'string_list' }))).toBe('Einen Eintrag je Zeile eingeben; ein leeres Feld lässt den Standard der Engine gelten.');
    expect(flagInputHint(def('--x', { kind: 'json_object' }))).toBe('Ein gültiges JSON-Objekt eingeben; ein leeres Feld lässt den Standard der Engine gelten.');
    expect(flagInputHint(def('--x', { kind: 'any' }))).toBe('Text oder JSON eingeben; ein leeres Feld lässt den Standard der Engine gelten.');
  });

  it('flagHelpParagraphs trennt Absätze, ohne den Wortlaut zu ändern', () => {
    expect(flagHelpParagraphs(def('--x', { kind: 'integer' }, { help: 'Erster Absatz.\nZweite Zeile.' }))).toEqual(['Erster Absatz.\nZweite Zeile.']);
    expect(flagHelpParagraphs(def('--x', { kind: 'integer' }, { help: 'Erster Absatz.\n\nZweiter Absatz.' }))).toEqual(['Erster Absatz.', 'Zweiter Absatz.']);
    expect(flagHelpParagraphs(def('--x', { kind: 'integer' }, { help: '  \n\n  ' }))).toEqual([]);
    expect(flagHelpParagraphs(def('--x', { kind: 'integer' }))).toEqual([]);
  });

  it('flagExampleNotes ordnet Beispiele nur dem Standard oder dem Typ zu', () => {
    expect(flagExampleNotes(def('--x', { kind: 'integer' }, { default: 8192 }))).toEqual([
      { value: '8192', note: 'Standard der Engine' },
      { value: '16384', note: 'doppelt so groß wie der Standard' },
      { value: '4096', note: 'halb so groß wie der Standard' },
    ]);
    expect(flagExampleNotes(def('--x', { kind: 'integer' }, { default: 0 }))).toEqual([{ value: '0', note: 'Standard der Engine' }]);
    expect(flagExampleNotes(def('--x', { kind: 'float' }))).toEqual([
      { value: '0.5', note: 'Beispielwert' },
      { value: '1.0', note: 'Beispielwert' },
    ]);
    expect(flagExampleNotes(def('--x', { kind: 'enum', choices: ['a', 'b'] }))).toEqual([
      { value: 'a', note: 'gültiger Auswahlwert' },
      { value: 'b', note: 'gültiger Auswahlwert' },
    ]);
    expect(flagExampleNotes(def('--x', { kind: 'bool', negation: '--no-x' }))).toEqual([
      { value: 'ein (--x)', note: 'schaltet das Flag ein' },
      { value: 'aus (--no-x)', note: 'schaltet das Flag aus' },
    ]);
    expect(flagExampleNotes(def('--x', { kind: 'string' }))).toEqual([{ value: 'ein Textwert', note: 'Beispieltext' }]);
    expect(flagExampleNotes(def('--x', { kind: 'string_list' }))).toEqual([{ value: 'ein Eintrag je Zeile', note: 'Format: ein Eintrag je Zeile' }]);
    expect(flagExampleNotes(def('--x', { kind: 'json_object' }))).toEqual([{ value: '{"schlüssel": "wert"}', note: 'Beispiel-JSON' }]);
    expect(flagExampleNotes(def('--x', { kind: 'any' }))).toEqual([{ value: 'Text oder JSON', note: 'Text oder JSON' }]);
  });
});

describe('FLAG-001 alle Flags einstellbar', () => {
  const all = { query: '', changedOnly: false, expert: true };
  const defs = schema.sections.flatMap((s) => s.params);

  it('FLAG-001/AK1: n Flags im Schema – n Flags auffindbar', () => {
    expect(names(filterGroups(grouping, schema, {}, all)).sort()).toEqual(defs.map((d) => d.name).sort());
  });

  it('FLAG-001/AK2: für jedes Flag gibt es ein Bedienelement', () => {
    for (const d of defs) expect(widgetFor(d.value_type)).toBeTruthy();
  });

  it('FLAG-001/AK3: kein Flag ist dauerhaft verborgen – jedes ist über die Suche erreichbar', () => {
    for (const d of defs) {
      const found = names(filterGroups(grouping, schema, {}, { query: d.name, changedOnly: false, expert: false }));
      expect(found).toContain(d.name);
    }
  });
});

describe('ENG-013 wiederholbare Abschnitte', () => {
  const sectioned: ParamSchema = {
    source: 'help_output',
    sections: [
      { key: 'server', repeatable: false, params: [def('port', { kind: 'integer' })] },
      { key: 'models', repeatable: true, params: [def('path', { kind: 'string' }), def('max-model-len', { kind: 'integer' })] },
    ],
  };
  const g: Grouping = {
    warnings: [],
    groups: [
      {
        id: 'uncategorized',
        title: 'Nicht zugeordnet',
        hint: '',
        params: [
          { key: 'server.port', section: 'server', name: 'port', priority: null, basic: false, is_new: true },
          { key: 'models.path', section: 'models', name: 'path', priority: null, basic: false, is_new: true },
          { key: 'models.max-model-len', section: 'models', name: 'max-model-len', priority: null, basic: false, is_new: true },
        ],
      },
    ],
  };

  it('ENG-013/AK1: Exemplare erscheinen als eigene Blöcke mit denselben Parametern', () => {
    const values = { 'models[b].path': '/b', 'models[a].path': '/a', 'models[a].max-model-len': 4 };
    const blocks = instanceBlocks(sectioned, values, []);
    expect(blocks.map((b) => [b.section, b.instance])).toEqual([
      ['models', 'a'],
      ['models', 'b'],
    ]);
    expect(blocks[1].params.map((p) => [p.key, p.def.name])).toEqual([
      ['models[b].path', 'path'],
      ['models[b].max-model-len', 'max-model-len'],
    ]);
    expect(instanceBlocks(sectioned, {}, [{ section: 'models', instance: 'neu' }]).map((b) => b.instance)).toEqual(['neu']);
    expect(removeInstance(values, 'models', 'a')).toEqual({ 'models[b].path': '/b' });
    // Parameter wiederholbarer Abschnitte stehen nicht zusätzlich in den Gruppen.
    expect(names(filterGroups(g, sectioned, {}, { query: '', changedOnly: false, expert: true }))).toEqual(['port']);
  });

  it('ENG-013/AK3: ohne wiederholbaren Abschnitt wird kein Hinzufügen angeboten', () => {
    expect(repeatableSections(schema)).toEqual([]);
    expect(repeatableSections(sectioned).map((s) => s.key)).toEqual(['models']);
    expect(validInstanceId('qwen-3')).toBe(true);
    expect(validInstanceId('qwen3.8-27b')).toBe(true);
    expect(validInstanceId('a[b]')).toBe(false);
    expect(validInstanceId('a b')).toBe(false);
    expect(validInstanceId('')).toBe(false);
  });

  it('FLAG-003/AK1, AK3: Suche, nur geänderte und Basis-Stufe wirken auch in wiederholbaren Abschnitten', () => {
    const s2: ParamSchema = {
      source: 'help_output',
      sections: [
        {
          key: 'models',
          repeatable: true,
          params: [
            def('kv-cache-dtype', { kind: 'string' }, { help: '8-bit cache dtype' }),
            def('max-model-len', { kind: 'integer' }, { help: 'context bound' }),
            def('obscure-flag', { kind: 'integer' }, { help: 'rare tuning knob' }),
          ],
        },
      ],
    };
    const g2: Grouping = {
      warnings: [],
      groups: [
        {
          id: 'memory',
          title: 'Speicher',
          hint: '',
          params: [
            { key: 'models.kv-cache-dtype', section: 'models', name: 'kv-cache-dtype', priority: 20, basic: true, is_new: false },
            { key: 'models.max-model-len', section: 'models', name: 'max-model-len', priority: 10, basic: true, is_new: false },
            { key: 'models.obscure-flag', section: 'models', name: 'obscure-flag', priority: 90, basic: false, is_new: false },
          ],
        },
      ],
    };
    const values = { 'models[qwen3.8-27b].kv-cache-dtype': 'i8' };

    // Basis-Stufe: nur basic (sortiert nach priority) und gesetzte
    const basic = filterInstanceBlocks(s2, g2, values, [], { query: '', changedOnly: false, expert: false });
    expect(basic).toHaveLength(1);
    expect(basic[0].params.map((p) => p.def.name)).toEqual(['max-model-len', 'kv-cache-dtype']);

    // Suche findet auch nicht-basic Parameter
    const found = filterInstanceBlocks(s2, g2, values, [], { query: 'obscure', changedOnly: false, expert: false });
    expect(found[0].params.map((p) => p.def.name)).toEqual(['obscure-flag']);

    // Suche nach kv-cache findet models[qwen3.8-27b].kv-cache-dtype
    const kv = filterInstanceBlocks(s2, g2, values, [], { query: 'kv-cache', changedOnly: false, expert: false });
    expect(kv[0].params.map((p) => p.key)).toEqual(['models[qwen3.8-27b].kv-cache-dtype']);

    // nur geänderte zeigt ausschließlich die gesetzten Werte
    const changed = filterInstanceBlocks(s2, g2, values, [], { query: '', changedOnly: true, expert: false });
    expect(changed[0].params.map((p) => p.key)).toEqual(['models[qwen3.8-27b].kv-cache-dtype']);
    expect(sectionChangedCount('models', s2, values)).toBe(1);
  });

  it('ENG-013: Parameter eines Exemplars lassen sich nach Zuordnungsgruppen gliedern', () => {
    const s3: ParamSchema = {
      source: 'help_output',
      sections: [
        {
          key: 'models',
          repeatable: true,
          params: [
            def('temp', { kind: 'float' }),
            def('max-model-len', { kind: 'integer' }),
            def('brand-new', { kind: 'string' }),
          ],
        },
      ],
    };
    const g3: Grouping = {
      warnings: [],
      groups: [
        {
          id: 'memory',
          title: 'Speicher und KV-Cache',
          hint: '',
          params: [{ key: 'models.max-model-len', section: 'models', name: 'max-model-len', priority: 10, basic: true, is_new: false }],
        },
        {
          id: 'sampling',
          title: 'Sampling',
          hint: '',
          params: [{ key: 'models.temp', section: 'models', name: 'temp', priority: 10, basic: true, is_new: false }],
        },
      ],
    };
    const blocks = filterInstanceBlocks(s3, g3, { 'models[qwen].max-model-len': 160000 }, [], { query: '', changedOnly: false, expert: true });
    const grouped = groupInstanceBlock(blocks[0], g3);
    expect(grouped.map((gr) => [gr.id, gr.title, gr.params.map((p) => p.def.name)])).toEqual([
      ['memory', 'Speicher und KV-Cache', ['max-model-len']],
      ['sampling', 'Sampling', ['temp']],
      ['uncategorized', 'Nicht zugeordnet', ['brand-new']],
    ]);
  });
});

describe('Server-Gruppe (E-049)', () => {
  const g: Grouping = {
    warnings: [],
    groups: [
      {
        id: 'server',
        title: 'Server',
        hint: '',
        params: [
          { key: 'server.host', section: 'server', name: 'host', priority: 10, basic: true, is_new: false },
          { key: 'server.port', section: 'server', name: 'port', priority: 20, basic: true, is_new: false },
          { key: 'server.api-key', section: 'server', name: 'api-key', priority: 30, basic: false, is_new: false },
        ],
      },
      {
        id: 'context',
        title: 'Kontext & Gedächtnis',
        hint: '',
        params: [{ key: 'models.max-model-len', section: 'models', name: 'max-model-len', priority: 10, basic: true, is_new: false }],
      },
    ],
  };

  it('serverSettingKeys nennt nur die Schlüssel der Server-Gruppe', () => {
    expect(serverSettingKeys(g)).toEqual(['server.host', 'server.port', 'server.api-key']);
  });

  it('differingServerSettings meldet nur abweichende Server-Schlüssel, keine Modell-Schlüssel', () => {
    const running = { 'server.host': '127.0.0.1', 'server.port': 9931, 'models.max-model-len': 8192 };
    const draft = { 'server.host': '127.0.0.1', 'server.port': 9932, 'models.max-model-len': 160000 };
    expect(differingServerSettings(g, running, draft)).toEqual(['server.port']);
  });

  it('differingServerSettings: gesetzter gegen ungesetzter Wert zählt als Abweichung', () => {
    expect(differingServerSettings(g, { 'server.port': 9931 }, {})).toEqual(['server.port']);
    expect(differingServerSettings(g, {}, {})).toEqual([]);
  });
});

describe('buildGroupNav (E-050)', () => {
  const g: Grouping = {
    warnings: [],
    groups: [
      { id: 'server', title: 'Server', hint: 'Prozess', params: [{ key: 'server.port', section: 'server', name: 'port', priority: 10, basic: true, is_new: false }] },
      { id: 'context', title: 'Kontext & Gedächtnis', hint: 'Kontext', params: [{ key: 'models.max-model-len', section: 'models', name: 'max-model-len', priority: 10, basic: true, is_new: false }] },
      { id: 'answers', title: 'Antwortstil & Kreativität', hint: 'Antwort', params: [{ key: 'models.temp', section: 'models', name: 'temp', priority: 10, basic: true, is_new: false }] },
    ],
  };
  const schema = {
    source: 'introspection',
    sections: [
      { key: 'server', repeatable: false, params: [def('port', { kind: 'integer' })] },
      { key: 'models', repeatable: true, params: [def('max-model-len', { kind: 'integer' }), def('temp', { kind: 'float' })] },
    ],
  } as unknown as ParamSchema;

  it('trennt Server- und Modell-Gruppen in eigene Abschnitte', () => {
    const values = { 'models[qwen].max-model-len': 8192, 'models[qwen].temp': 0.5 };
    const flat = filterGroups(g, schema, {}, { query: '', changedOnly: false, expert: true });
    const blocks = filterInstanceBlocks(schema, g, values, [], { query: '', changedOnly: false, expert: true });
    const nav = buildGroupNav(g, flat, blocks, values);
    expect(nav.map((s) => [s.id, s.entries.map((e) => e.id)])).toEqual([
      ['server', ['server']],
      ['model', ['context', 'answers']],
    ]);
    expect(nav[1].entries[0]).toMatchObject({ title: 'Kontext & Gedächtnis', count: 1 });
  });

  it('zählt geänderte Werte über flache und Exemplar-Parameter hinweg', () => {
    const flat = filterGroups(g, schema, {}, { query: '', changedOnly: false, expert: true });
    const blocks = filterInstanceBlocks(schema, g, { 'models[qwen].temp': 0.7 }, [], { query: '', changedOnly: false, expert: true });
    const nav = buildGroupNav(g, flat, blocks, { 'models[qwen].temp': 0.7 });
    expect(nav[1].entries.find((e) => e.id === 'answers')).toMatchObject({ count: 1, changed: 1 });
  });

  it('setzt Favoriten als ersten Abschnitt, sobald ein sichtbares Flag markiert ist', () => {
    const values = { 'models[qwen].temp': 0.7 };
    const flat = filterGroups(g, schema, {}, { query: '', changedOnly: false, expert: true });
    const blocks = filterInstanceBlocks(schema, g, values, [], { query: '', changedOnly: false, expert: true });
    const nav = buildGroupNav(g, flat, blocks, values, new Set(['server.port', 'models[qwen].temp']));
    expect(nav.map((s) => [s.id, s.entries.map((e) => e.id)])).toEqual([
      ['favorites', ['favorites']],
      ['server', ['server']],
      ['model', ['context', 'answers']],
    ]);
    expect(nav[0]).toMatchObject({ id: 'favorites', title: 'Favoriten' });
    expect(nav[0].entries[0]).toMatchObject({ id: FAVORITES_GROUP_ID, title: 'Favoriten', count: 2, changed: 1 });
    // Duplikat: die Originalgruppen behalten ihre Zähler.
    expect(nav[1].entries[0]).toMatchObject({ id: 'server', count: 1 });
    expect(nav[2].entries.find((e) => e.id === 'answers')).toMatchObject({ count: 1, changed: 1 });
  });

  it('zeigt Favoriten ohne Markierung nicht und zählt Exemplar-Favoriten', () => {
    const values = { 'models[qwen].temp': 0.7 };
    const flat = filterGroups(g, schema, {}, { query: '', changedOnly: false, expert: true });
    const blocks = filterInstanceBlocks(schema, g, values, [], { query: '', changedOnly: false, expert: true });
    expect(buildGroupNav(g, flat, blocks, values).map((s) => s.id)).toEqual(['server', 'model']);
    expect(buildGroupNav(g, flat, blocks, values, new Set()).map((s) => s.id)).toEqual(['server', 'model']);
    const nav = buildGroupNav(g, flat, blocks, values, new Set(['models[qwen].temp']));
    expect(nav[0].entries[0]).toMatchObject({ count: 1, changed: 1 });
  });

  it('versteckt Favoriten, wenn das markierte Flag durch den Filter ausfällt', () => {
    const values = { 'models[qwen].max-model-len': 8192, 'models[qwen].temp': 0.5 };
    const flat = filterGroups(g, schema, values, { query: 'max', changedOnly: false, expert: true });
    const blocks = filterInstanceBlocks(schema, g, values, [], { query: 'max', changedOnly: false, expert: true });
    const nav = buildGroupNav(g, flat, blocks, values, new Set(['models[qwen].temp']));
    expect(nav.map((s) => s.id)).not.toContain('favorites');
  });
});

describe('Favoriten (localStorage)', () => {
  it('schlüsselt nach Engine und Flag und parst beschädigten Speicher als leer', () => {
    expect(favoriteKey('e1', 'server.port')).toBe('e1::server.port');
    expect(parseFavorites(null)).toEqual([]);
    expect(parseFavorites('kein json')).toEqual([]);
    expect(parseFavorites('{"a":1}')).toEqual([]);
    expect(parseFavorites('["e1::a", 42, "e1::b"]')).toEqual(['e1::a', 'e1::b']);
  });

  it('setzt und entfernt eine Markierung ohne andere Einträge zu berühren', () => {
    const added = toggleFavoriteKey([], 'e1', 'server.port');
    expect(added).toEqual(['e1::server.port']);
    expect(toggleFavoriteKey(added, 'e1', 'server.port')).toEqual([]);
    expect(toggleFavoriteKey(['e2::server.port'], 'e1', 'server.port')).toEqual(['e2::server.port', 'e1::server.port']);
    expect(added).toEqual(['e1::server.port']); // Eingabe unverändert
  });
});
