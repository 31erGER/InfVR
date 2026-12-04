import { describe, expect, it } from 'vitest';
import { filterGroups, parseInput, widgetFor } from './params';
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
      params: [{ key: '--port', section: '', name: '--port', priority: 1, basic: true, is_new: false }],
    },
    {
      id: 'memory',
      title: 'Speicher',
      params: [
        { key: '--kv-cache-dtype', section: '', name: '--kv-cache-dtype', priority: 1, basic: false, is_new: false },
        { key: '--enforce-eager', section: '', name: '--enforce-eager', priority: 2, basic: false, is_new: false },
      ],
    },
    {
      id: 'uncategorized',
      title: 'Nicht zugeordnet',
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
      groups: [{ id: 'uncategorized', title: 'x', params: many.sections[0].params.map((p) => ({ key: p.name, section: '', name: p.name, priority: null, basic: false, is_new: true })) }],
    };
    filterGroups(big, many, {}, { query: 'flag-3', changedOnly: false, expert: true });
    const start = performance.now();
    for (const q of ['f', 'fl', 'fla', 'flag-1', 'flag-19', 'xxx']) {
      filterGroups(big, many, {}, { query: q, changedOnly: false, expert: false });
    }
    expect((performance.now() - start) / 6).toBeLessThan(16);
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
    expect(parseInput({ kind: 'json_object' }, '[1]').ok).toBe(false);
    expect(parseInput({ kind: 'string_list' }, 'a\nb\n')).toEqual({ ok: true, value: ['a', 'b'] });
    expect(parseInput({ kind: 'string_list' }, '').ok).toBe(false);
  });
});
